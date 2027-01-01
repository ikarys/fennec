//! What an agent keeps of a conversation: its own log, and the tokens Fennec counts beside it.
//!
//! The log is written in the sandbox: it is read as what anyone could have put there.

use std::fs;
use std::path::{Path, PathBuf};

use fennec_core::context::{Kind, Part};
use fennec_core::conversation::Usage;
use fennec_engine::session::entry::Entry;
use fennec_engine::session::makeup;
use fennec_engine::session::tokens::{self, Around};
use serde_json::Value;

/// How one program keeps its sessions.
#[derive(Debug)]
pub struct Way {
    /// What the name of its sessions starts with in a conversation: each engine has its own.
    pub mark: &'static str,
    /// The folder of a conversation it keeps, beside the memory of our engine and never in it: what runs there could
    /// leave a link to anywhere.
    pub folder: &'static str,
    /// Where its logs are in that folder. The sandbox only has this part.
    pub logs: &'static str,
    /// Finds the log of a session among its logs.
    pub log: fn(&Path, &str) -> Option<PathBuf>,
    /// The last point of a log it can start again from, by its name.
    pub last: fn(&str) -> Option<String>,
    /// What a session holds, or this much of its log, as our engine would have written it.
    pub entries: fn(&Kept, &str, Option<u64>) -> Option<Vec<Entry>>,
}

/// What one program keeps of one conversation.
#[derive(Debug)]
pub struct Kept {
    /// How.
    way: &'static Way,
    /// Where.
    root: PathBuf,
}

/// Where a turn starts from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum From {
    /// Nothing: a new session.
    Nothing,
    /// The end of a session.
    Session(String),
    /// A point of a session, in a new one: the user went back.
    Point {
        /// The session.
        session: String,
        /// The last point of it that still holds.
        at: String,
    },
}

impl Way {
    /// The name of a session, without what says whose it is. `None` when it is not one of this program.
    pub fn own<'a>(&self, session: &'a str) -> Option<&'a str> {
        session.strip_prefix(self.mark).filter(|id| is_name(id))
    }

    /// The name a conversation keeps for a session of this program.
    pub fn told(&self, id: &str) -> String {
        format!("{}{id}", self.mark)
    }

    /// What is kept beside this memory of our engine.
    pub fn beside(&'static self, memory: &Path) -> Kept {
        Kept {
            way: self,
            root: memory.with_file_name(self.folder),
        }
    }
}

impl Kept {
    /// Where the tokens are counted. Nothing of the sandbox goes there.
    pub fn folder(&self) -> &Path {
        &self.root
    }

    /// The folder of the logs, for the sandbox.
    pub fn logs(&self) -> PathBuf {
        self.root.join(self.way.logs)
    }

    /// What was spent here, and what this session holds.
    pub fn spent(&self, id: Option<&str>) -> Option<Usage> {
        tokens::total(self.folder(), id)
    }

    /// How long the log of a session is: 0 when there is none, `None` when something else took its place.
    pub fn length(&self, id: &str) -> Option<u64> {
        let log = (self.way.log)(&self.logs(), id);
        match log.map(fs::symlink_metadata) {
            Some(Ok(log)) => log.is_file().then_some(log.len()),
            _ => Some(0),
        }
    }

    /// Where the next turn starts from. Without a log that can be gone on with, from nothing.
    pub fn from(&self, session: Option<&str>, length: Option<u64>) -> From {
        let known = session.filter(|id| self.length(id).is_some_and(|length| length > 0));
        let Some(id) = known else {
            return From::Nothing;
        };
        let Some(length) = length else {
            return From::Session(id.into());
        };
        let log = self.read(id, Some(length));
        let at = log.and_then(|log| (self.way.last)(&log));
        at.filter(|at| is_name(at))
            .map_or(From::Nothing, |at| From::Point {
                session: id.into(),
                at,
            })
    }

    /// The log of a session, or this much of it. `None` when it does not hold that much.
    pub fn read(&self, id: &str, length: Option<u64>) -> Option<String> {
        let mut log = tokens::read(&(self.way.log)(&self.logs(), id)?).ok()?;
        if let Some(length) = length {
            let end = usize::try_from(length)
                .ok()
                .filter(|end| *end <= log.len())?;
            log.truncate(log.floor_char_boundary(end));
        }
        Some(log)
    }

    /// What a session is made of. What the log does not tell, the rules and the tools, is the rest of what it holds.
    pub fn makeup(&self, id: &str, length: Option<u64>) -> Option<Vec<Part>> {
        let entries = (self.way.entries)(self, id, length)?;
        let mut parts = makeup::parts(&entries, Around::default());
        let held = self.spent(Some(id)).map_or(0, |usage| usage.context);
        let known: u64 = parts.iter().map(|part| part.weight).sum();
        if held > known {
            parts.push(Part {
                kind: Kind::Standing,
                weight: held - known,
                count: 0,
                pieces: Vec::new(),
            });
        }
        Some(parts)
    }
}

/// Whether a text can name a session or a point of it: it goes in a path, and among arguments.
pub fn is_name(id: &str) -> bool {
    let fits = |c: char| c.is_ascii_alphanumeric() || c == '-';
    !id.is_empty() && !id.starts_with('-') && id.chars().all(fits)
}

/// The lines of a log. What is not one of them is left out.
pub fn lines(log: &str) -> impl Iterator<Item = Value> {
    log.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
}

/// The blocks of a message, none when it is only text.
pub fn blocks(content: &Value) -> impl Iterator<Item = &Value> {
    content.as_array().into_iter().flatten()
}

/// The text of a message, or of what a tool gave.
pub fn words(content: &Value) -> String {
    if let Some(text) = content.as_str() {
        return text.into();
    }
    let texts = blocks(content).filter_map(|block| block["text"].as_str());
    texts.collect::<Vec<_>>().join("\n")
}
