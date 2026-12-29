//! A session: what happened, one line a time on disk, so that a turn killed at any moment loses nothing.

pub mod entry;
pub mod history;
pub mod tokens;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::Tokens;
use crate::session::entry::{Entry, Picture};

/// Folder of the logs, in the memory.
const LOGS: &str = "sessions";
/// Folder of the pictures the model looked at, in the memory.
const PICTURES: &str = "pictures";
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
    pub fn open(memory: &Path, id: Option<&str>) -> io::Result<Self> {
        fs::create_dir_all(memory.join(LOGS))?;
        let known = id.filter(|id| is_name(id) && path(memory, id).is_file());
        let id = known.map_or_else(new_name, str::to_owned);
        let path = path(memory, &id);
        let kept = if known.is_some() {
            // A kill can cut a character in two.
            String::from_utf8_lossy(&fs::read(&path)?).into_owned()
        } else {
            String::new()
        };
        let mut log = OpenOptions::new().create(true).append(true).open(&path)?;
        if !kept.is_empty() && !kept.ends_with('\n') {
            // A kill in the middle of a line: the next one must not be glued to it.
            log.write_all(b"\n")?;
        }
        let entries = kept
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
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
    pub fn count(&self, tokens: Tokens) -> io::Result<()> {
        tokens::add(&self.memory, &self.id, tokens)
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
        let mut session = Session::open(memory.path(), None).unwrap();
        session.append(asked("hello")).unwrap();
        session.append(calling("a")).unwrap();
        let again = Session::open(memory.path(), Some(session.id())).unwrap();
        assert_eq!(again.id(), session.id());
        assert_eq!(again.entries(), session.entries());
    }

    #[test]
    fn an_unknown_name_starts_a_new_session() {
        let memory = tempfile::tempdir().unwrap();
        for name in ["ses_of_another_engine", "../escape", ""] {
            let session = Session::open(memory.path(), Some(name)).unwrap();
            assert_ne!(session.id(), name);
            assert!(session.entries().is_empty());
        }
    }

    #[test]
    fn only_a_new_session_begins_from_the_past() {
        let memory = tempfile::tempdir().unwrap();
        let mut session = Session::open(memory.path(), Some("ses_other")).unwrap();
        session.begin_from("before").unwrap();
        session.begin_from("again").unwrap();
        assert!(matches!(session.entries(), [Entry::Compacted { text }] if text == "before"));
    }

    #[test]
    fn a_line_cut_by_a_kill_is_dropped_and_the_log_goes_on() {
        let memory = tempfile::tempdir().unwrap();
        let mut session = Session::open(memory.path(), None).unwrap();
        session.append(asked("one")).unwrap();
        session
            .log
            .write_all(b"{\"kind\":\"asked\",\"text\":\"\xc3")
            .unwrap();
        let mut again = Session::open(memory.path(), Some(session.id())).unwrap();
        again.append(asked("two")).unwrap();
        let last = Session::open(memory.path(), Some(session.id())).unwrap();
        assert_eq!(last.entries(), [asked("one"), asked("two")]);
    }

    #[test]
    fn a_call_without_a_result_gets_one() {
        let memory = tempfile::tempdir().unwrap();
        let mut session = Session::open(memory.path(), None).unwrap();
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
        let mut session = Session::open(memory.path(), None).unwrap();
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
