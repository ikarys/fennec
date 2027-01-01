//! What every turn took, one line each: a session can go without its count.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use fennec_core::conversation::{Conversation, Role};
use fennec_core::spent::{Line, Totals};
use fennec_core::view::entry::key_of;

use crate::error::Result;
use crate::fennec::Fennec;
use crate::store::{lock, now};

/// The file, and what it comes to.
#[derive(Debug)]
pub struct Ledger {
    /// Where it is written.
    path: PathBuf,
    /// The total of each project. Held while the file is read or written.
    totals: Mutex<Totals>,
}

impl Ledger {
    /// Reads it. There is none before the first turn.
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let ledger = Self {
            path,
            totals: Mutex::default(),
        };
        let mut totals = Totals::default();
        for line in ledger.lines()? {
            totals.add(&line.project, line.spent);
        }
        *lock(&ledger.totals) = totals;
        Ok(ledger)
    }

    /// The total of each project.
    pub fn totals(&self) -> Totals {
        lock(&self.totals).clone()
    }

    /// Every line, in the order they were written. One that cannot be read is skipped: a crash can cut the last one.
    // ponytail: the whole file at each look, about 250 bytes a turn. One file a year if it is ever felt.
    pub fn lines(&self) -> io::Result<Vec<Line>> {
        let _still = lock(&self.totals);
        let kept = self.read()?;
        let lines = kept.split(|byte| *byte == b'\n');
        Ok(lines
            .filter_map(|line| serde_json::from_slice(line).ok())
            .collect())
    }

    /// Adds lines: all of them, or none.
    fn add(&self, lines: &[Line]) -> io::Result<()> {
        if lines.is_empty() {
            return Ok(());
        }
        let mut totals = lock(&self.totals);
        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(&self.path)?;
        let before = file.metadata()?.len();
        let mut text = Vec::new();
        if before > 0 && !ends_a_line(&mut file)? {
            // Cut by a crash: what comes next must not be lost with it.
            text.push(b'\n');
        }
        for line in lines {
            serde_json::to_writer(&mut text, line)?;
            text.push(b'\n');
        }
        if let Err(error) = file.write_all(&text) {
            // A full disk can take half of it, which would then be counted twice.
            let _ = file.set_len(before);
            return Err(error);
        }
        for line in lines {
            totals.add(&line.project, line.spent);
        }
        Ok(())
    }

    /// Drops the lines of a project that leaves. The ones that cannot be read stay.
    pub fn forget(&self, project: &str) -> io::Result<()> {
        let mut totals = lock(&self.totals);
        let kept = self.read()?;
        let theirs = |line: &[u8]| {
            serde_json::from_slice::<Line>(line).is_ok_and(|line| line.project == project)
        };
        let left: Vec<u8> = kept
            .split_inclusive(|byte| *byte == b'\n')
            .filter(|line| !theirs(line))
            .flatten()
            .copied()
            .collect();
        if left.len() < kept.len() {
            let aside = self.path.with_extension("tmp");
            fs::write(&aside, left)?;
            fs::rename(aside, &self.path)?;
        }
        totals.forget(project);
        Ok(())
    }

    /// What the file holds, nothing before there is one.
    fn read(&self) -> io::Result<Vec<u8>> {
        match fs::read(&self.path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            read => read,
        }
    }
}

/// Whether the last line of a file that is not empty is whole.
fn ends_a_line(file: &mut File) -> io::Result<bool> {
    let mut last = [0];
    file.seek(SeekFrom::End(-1))?;
    file.read_exact(&mut last)?;
    Ok(last == *b"\n")
}

/// Counts a turn that started at `asked`, for the project of its conversation. `by` is who worked, as `tool:model`.
pub fn count(app: &Fennec, c: &mut Conversation, by: &str, asked: f64) {
    let at = now();
    let took = ((at - asked).max(0.0) * 1000.0) as u64;
    let (spent, counted) = c.spent_since(took);
    let line = Line {
        at,
        project: key_of(c).into(),
        model: by.into(),
        spent,
    };
    // What could not be written is no reason to lose the turn: its tokens are counted with the next one.
    if app.ledger.add(&[line]).is_ok() {
        c.counted = Some(counted);
    }
}

/// Counts the conversations that are older than the ledger, in one line each. Its day is the one of their last answer, and
/// their time the one their answers kept: nothing tells more.
pub fn catch_up(app: &Fennec) -> Result<()> {
    let old = app.store.pick(|c| {
        let took = c.messages.iter().filter_map(|message| message.took);
        let (spent, counted) = c.spent_since(took.map(|took| took.ms).sum());
        let waits = c.counted.is_none() && spent != Default::default();
        let answer = c.messages.iter().rfind(|m| m.role == Role::Agent);
        let line = Line {
            at: answer.map_or(c.updated, |answer| answer.at),
            project: key_of(c).into(),
            model: String::new(),
            spent,
        };
        waits.then(|| (c.id.clone(), line, counted))
    });
    let lines: Vec<Line> = old.iter().map(|(_, line, _)| line.clone()).collect();
    app.ledger.add(&lines)?;
    for (id, _, counted) in old {
        app.store.note(&id, |c| {
            c.counted = Some(counted);
            Ok(())
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use fennec_core::spent::Spent;

    use super::*;

    fn line(project: &str, input: u64) -> Line {
        Line {
            at: 1.5,
            project: project.into(),
            model: "Fennec:m".into(),
            spent: Spent {
                input,
                ..Spent::default()
            },
        }
    }

    #[test]
    fn a_line_cut_by_a_crash_is_lost_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.jsonl");
        let ledger = Ledger::open(path.clone()).unwrap();
        ledger.add(&[line("/h/a", 1), line("/h/b", 2)]).unwrap();
        let whole = fs::read(&path).unwrap();
        fs::write(&path, [&whole[..], b"{\"at\":3,\"proj"].concat()).unwrap();

        let ledger = Ledger::open(path.clone()).unwrap();
        ledger.add(&[line("/h/a", 4)]).unwrap();
        let ledger = Ledger::open(path).unwrap();
        let read = [line("/h/a", 1), line("/h/b", 2), line("/h/a", 4)];
        assert_eq!(ledger.lines().unwrap(), read);
        assert_eq!(ledger.totals().of("/h/a").input, 5);
    }

    #[test]
    fn a_project_leaves_with_its_lines_and_no_other() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.jsonl");
        let ledger = Ledger::open(path.clone()).unwrap();
        ledger.forget("/h/a").unwrap();
        ledger.add(&[line("/h/a", 1), line("/h/b", 2)]).unwrap();
        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b"of a later version\n").unwrap();
        ledger.forget("/h/a").unwrap();
        assert_eq!(ledger.lines().unwrap(), [line("/h/b", 2)]);
        assert_eq!(ledger.totals().of("/h/a"), Spent::default());
        let left = fs::read_to_string(path).unwrap();
        assert!(left.ends_with("of a later version\n"), "{left}");
    }
}
