//! A session: what happened, one line a time on disk, so that a turn killed at any moment loses nothing.

pub mod entry;
pub mod history;
pub mod makeup;
pub mod tokens;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::Tokens;
use crate::session::entry::{Entry, Picture};
use crate::session::tokens::Around;

/// Folder of the logs, in the memory.
pub(crate) const LOGS: &str = "sessions";
/// Folder of the pictures the model looked at, in the memory.
pub(crate) const PICTURES: &str = "pictures";
/// What the model reads for a call whose tool never ended.
const INTERRUPTED: &str =
    "Error: interrupted before the end. What it did, if anything, is not known: check first.";

/// An open session.
#[derive(Debug)]
pub struct Session {
    /// Its name.
    id: String,
    /// Where all sessions of this conversation are kept.
    memory: PathBuf,
    /// Its log.
    log: File,
    /// What the log holds.
    entries: Vec<Entry>,
}

impl Session {
    /// Goes on with a session, or starts a new one when there is none of this name.
    ///
    /// With a length, starts a new one from that many bytes of it: the user went back, and may come back once more.
    pub fn open(memory: &Path, id: Option<&str>, length: Option<u64>) -> io::Result<Self> {
        fs::create_dir_all(memory.join(LOGS))?;
        let known = id.filter(|id| is_name(id) && path(memory, id).is_file());
        let mut kept = match known {
            Some(id) => fs::read(path(memory, id))?,
            None => Vec::new(),
        };
        if let Some(length) = length {
            kept.truncate(usize::try_from(length).unwrap_or(usize::MAX));
        }
        let id = known
            .filter(|_| length.is_none())
            .map_or_else(new_name, str::to_owned);
        let mut log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path(memory, &id))?;
        if length.is_some() {
            log.write_all(&kept)?;
        }
        // A kill can cut a character in two.
        let kept = String::from_utf8_lossy(&kept);
        if !kept.is_empty() && !kept.ends_with('\n') {
            // A kill in the middle of a line: the next one must not be glued to it.
            log.write_all(b"\n")?;
        }
        let entries = read(&kept);
        Ok(Self {
            id,
            memory: memory.into(),
            log,
            entries,
        })
    }

    /// Its name.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// What happened, oldest first.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Folder of its pictures.
    pub fn pictures(&self) -> PathBuf {
        self.memory.join(PICTURES)
    }

    /// Writes down what happened.
    pub fn append(&mut self, entry: Entry) -> io::Result<()> {
        let mut line = serde_json::to_vec(&entry)?;
        line.push(b'\n');
        self.log.write_all(&line)?;
        self.entries.push(entry);
        Ok(())
    }

    /// Starts from what was said elsewhere. A session that already holds something knows better.
    pub fn begin_from(&mut self, past: &str) -> io::Result<()> {
        if !self.entries.is_empty() {
            return Ok(());
        }
        self.append(Entry::Compacted { text: past.into() })
    }

    /// Keeps a picture, to be named by an entry.
    pub fn keep(&self, mime: &str, bytes: &[u8]) -> io::Result<Picture> {
        let folder = self.pictures();
        fs::create_dir_all(&folder)?;
        let file = format!("{}-{}", self.id, self.entries.len());
        fs::write(folder.join(&file), bytes)?;
        Ok(Picture {
            file,
            mime: mime.into(),
        })
    }

    /// Counts what an exchange cost.
    pub fn count(&self, tokens: Tokens, around: Around) -> io::Result<()> {
        tokens::add(&self.memory, &self.id, tokens, around)
    }

    /// Replaces all it holds by a summary, for the model.
    pub fn compact(&mut self, text: String, around: Around) -> io::Result<()> {
        self.append(Entry::Compacted { text })?;
        let context = history::size(&self.entries, around.total());
        tokens::shrink(&self.memory, &self.id, around, context)
    }

    /// Gives a result to the calls a kill left without one: the model server refuses a conversation with such calls.
    pub fn close_open_calls(&mut self) -> io::Result<()> {
        for call in history::open_calls(&self.entries) {
            self.append(Entry::Returned {
                call,
                text: INTERRUPTED.into(),
                picture: None,
            })?;
        }
        Ok(())
    }
}

/// How long the log of a session is, in bytes: 0 when there is none yet, `None` when something else took its place.
pub fn length(memory: &Path, id: Option<&str>) -> Option<u64> {
    let Some(id) = id.filter(|id| is_name(id)) else {
        return Some(0);
    };
    // Asked from outside the sandbox: a link left there is not followed.
    match fs::symlink_metadata(path(memory, id)) {
        Ok(log) => log.is_file().then_some(log.len()),
        Err(error) => (error.kind() == io::ErrorKind::NotFound).then_some(0),
    }
}

/// The entries of a log. A line cut by a kill is dropped.
fn read(log: &str) -> Vec<Entry> {
    log.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// The log of a session.
fn path(memory: &Path, id: &str) -> PathBuf {
    memory.join(LOGS).join(format!("{id}.jsonl"))
}

/// Whether a text can be the name of a session, so that no other file is ever opened.
fn is_name(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A name never used in this memory: one turn at a time runs there.
fn new_name() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    format!("s-{:x}", now.unwrap_or_default().as_nanos())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Call;

    fn asked(text: &str) -> Entry {
        Entry::Asked { text: text.into() }
    }

    fn calling(id: &str) -> Entry {
        Entry::Answered {
            text: String::new(),
            thinking: "hm".into(),
            calls: vec![Call {
                id: id.into(),
                name: "read".into(),
                arguments: "{}".into(),
            }],
            tokens: Tokens::default(),
        }
    }

    #[test]
    fn a_session_is_found_again_as_it_was_left() {
        let memory = tempfile::tempdir().unwrap();
        let mut session = Session::open(memory.path(), None, None).unwrap();
        session.append(asked("hello")).unwrap();
        session.append(calling("a")).unwrap();
        let again = Session::open(memory.path(), Some(session.id()), None).unwrap();
        assert_eq!(again.id(), session.id());
        assert_eq!(again.entries(), session.entries());
    }

    #[test]
    fn an_unknown_name_starts_a_new_session() {
        let memory = tempfile::tempdir().unwrap();
        for name in ["ses_of_another_engine", "../escape", ""] {
            let session = Session::open(memory.path(), Some(name), None).unwrap();
            assert_ne!(session.id(), name);
            assert!(session.entries().is_empty());
        }
    }

    #[test]
    fn going_back_starts_a_new_session_and_leaves_the_other() {
        let memory = tempfile::tempdir().unwrap();
        let mut first = Session::open(memory.path(), None, None).unwrap();
        first.append(asked("one")).unwrap();
        let id = Some(first.id());
        let one = length(memory.path(), id);
        first.append(asked("two")).unwrap();
        let mut back = Session::open(memory.path(), Some(first.id()), one).unwrap();
        assert_ne!(back.id(), first.id());
        back.append(asked("other")).unwrap();
        let read = |id| {
            Session::open(memory.path(), Some(id), None)
                .unwrap()
                .entries
        };
        assert_eq!(read(back.id()), [asked("one"), asked("other")]);
        assert_eq!(read(first.id()), [asked("one"), asked("two")]);
        let none = Session::open(memory.path(), Some(first.id()), Some(0)).unwrap();
        assert!(none.entries().is_empty());
    }

    #[test]
    fn the_length_of_what_is_not_a_log_is_unknown() {
        let memory = tempfile::tempdir().unwrap();
        let session = Session::open(memory.path(), None, None).unwrap();
        let long = |id| length(memory.path(), id);
        assert_eq!(
            [None, Some("ses_old"), Some("s-none"), Some(session.id())].map(long),
            [Some(0); 4]
        );
        let link = path(memory.path(), "s-link");
        std::os::unix::fs::symlink("/etc/passwd", link).unwrap();
        assert_eq!(long(Some("s-link")), None);
    }

    #[test]
    fn only_a_new_session_begins_from_the_past() {
        let memory = tempfile::tempdir().unwrap();
        let mut session = Session::open(memory.path(), Some("ses_other"), None).unwrap();
        session.begin_from("before").unwrap();
        session.begin_from("again").unwrap();
        assert!(matches!(session.entries(), [Entry::Compacted { text }] if text == "before"));
    }

    #[test]
    fn a_line_cut_by_a_kill_is_dropped_and_the_log_goes_on() {
        let memory = tempfile::tempdir().unwrap();
        let mut session = Session::open(memory.path(), None, None).unwrap();
        session.append(asked("one")).unwrap();
        session
            .log
            .write_all(b"{\"kind\":\"asked\",\"text\":\"\xc3")
            .unwrap();
        let mut again = Session::open(memory.path(), Some(session.id()), None).unwrap();
        again.append(asked("two")).unwrap();
        let last = Session::open(memory.path(), Some(session.id()), None).unwrap();
        assert_eq!(last.entries(), [asked("one"), asked("two")]);
    }

    #[test]
    fn a_call_without_a_result_gets_one() {
        let memory = tempfile::tempdir().unwrap();
        let mut session = Session::open(memory.path(), None, None).unwrap();
        session.append(calling("a")).unwrap();
        session.close_open_calls().unwrap();
        session.close_open_calls().unwrap();
        let [_, Entry::Returned { call, text, .. }] = session.entries() else {
            panic!("one result, once: {:?}", session.entries());
        };
        assert_eq!((call.as_str(), text.as_str()), ("a", INTERRUPTED));
    }

    #[test]
    fn pictures_do_not_replace_each_other() {
        let memory = tempfile::tempdir().unwrap();
        let mut session = Session::open(memory.path(), None, None).unwrap();
        let first = session.keep("image/png", b"1").unwrap();
        session.append(asked("next")).unwrap();
        let second = session.keep("image/png", b"2").unwrap();
        assert_eq!(fs::read(session.pictures().join(first.file)).unwrap(), b"1");
        assert_eq!(
            fs::read(session.pictures().join(second.file)).unwrap(),
            b"2"
        );
    }
}
