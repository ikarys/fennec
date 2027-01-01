//! What Claude Code keeps of a conversation: its own log, and the tokens Fennec counts beside it.
//!
//! The log is written in the sandbox: it is read as what anyone could have put there.

use std::fs;
use std::path::{Path, PathBuf};

use fennec_core::context::{Kind, Part};
use fennec_engine::model::{Call, Tokens};
use fennec_engine::session::entry::{Entry, Picture};
use fennec_engine::session::makeup;
use fennec_engine::session::tokens::{self, Around};
use serde_json::Value;

use crate::engine::claude::command::From;

/// What the name of its sessions starts with in a conversation: another engine has other ones.
const MARK: &str = "claude:";
/// The folder of a conversation this engine keeps, beside the memory of ours and never in it: what runs there could
/// leave a link to anywhere.
pub const FOLDER: &str = "claude";
/// Where it puts the sessions of the folder it works in, `/work`.
const LOGS: &str = "projects/-work";

/// What is kept of one conversation.
#[derive(Debug)]
pub struct Kept(PathBuf);

/// The name of a session, without what says whose it is. `None` when it is not one of Claude Code.
pub fn own(session: &str) -> Option<&str> {
    session.strip_prefix(MARK).filter(|id| is_name(id))
}

/// The name a conversation keeps for a session of Claude Code.
pub fn told(id: &str) -> String {
    format!("{MARK}{id}")
}

/// Whether a text can name a session or a message: it goes in a path, and among arguments.
pub fn is_name(id: &str) -> bool {
    let fits = |c: char| c.is_ascii_alphanumeric() || c == '-';
    !id.is_empty() && !id.starts_with('-') && id.chars().all(fits)
}

impl Kept {
    /// What is kept beside this memory of our engine.
    pub fn beside(memory: &Path) -> Self {
        Self(memory.with_file_name(FOLDER))
    }

    /// Where the tokens are counted. Nothing of the sandbox goes there.
    pub fn folder(&self) -> &Path {
        &self.0
    }

    /// The folder of the logs, for the sandbox.
    pub fn sessions(&self) -> PathBuf {
        self.0.join("projects")
    }

    /// The log of a session.
    fn log(&self, id: &str) -> PathBuf {
        self.0.join(LOGS).join(format!("{id}.jsonl"))
    }

    /// How long the log of a session is: 0 when there is none, `None` when something else took its place.
    pub fn length(&self, id: &str) -> Option<u64> {
        match fs::symlink_metadata(self.log(id)) {
            Ok(log) => log.is_file().then_some(log.len()),
            Err(_) => Some(0),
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
        let message = self
            .read(id, Some(length))
            .and_then(|log| last_answer(&log));
        message.map_or(From::Nothing, |message| From::Message {
            session: id.into(),
            message,
        })
    }

    /// The log of a session, or this much of it. `None` when it does not hold that much.
    fn read(&self, id: &str, length: Option<u64>) -> Option<String> {
        let mut log = tokens::read(&self.log(id)).ok()?;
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
        let entries = entries(&self.read(id, length)?);
        let mut parts = makeup::parts(&entries, Around::default());
        let held = tokens::total(self.folder(), Some(id)).map_or(0, |usage| usage.context);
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

/// The lines of a log that are of the conversation itself: not of a helper, nor of the program.
fn lines(log: &str) -> impl Iterator<Item = Value> {
    log.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| line["isSidechain"] != true)
}

/// The last answer of a log, by its name.
fn last_answer(log: &str) -> Option<String> {
    let answers = lines(log).filter(|line| line["type"] == "assistant");
    let names = answers.filter_map(|line| Some(line["uuid"].as_str()?.to_owned()));
    names.filter(|name| is_name(name)).last()
}

/// What a log holds, as our engine would have written it.
fn entries(log: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    for line in lines(log) {
        let content = &line["message"]["content"];
        match line["type"].as_str() {
            Some("assistant") => entries.extend(blocks(content).filter_map(answered)),
            Some("user") if line["isCompactSummary"] == true => entries.push(Entry::Compacted {
                text: words(content),
            }),
            // Told by the program, not by the user.
            Some("user") if line["isMeta"] == true => {}
            Some("user") => {
                entries.extend(blocks(content).filter_map(returned));
                let text = words(content);
                if !text.is_empty() {
                    entries.push(Entry::Asked { text });
                }
            }
            _ => {}
        }
    }
    entries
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

/// A block of an answer.
fn answered(block: &Value) -> Option<Entry> {
    let text = |name: &str| block[name].as_str().unwrap_or_default().to_owned();
    let (mut said, mut thinking, mut calls) = (String::new(), String::new(), Vec::new());
    match block["type"].as_str()? {
        "text" => said = text("text"),
        "thinking" => thinking = text("thinking"),
        "tool_use" => calls.push(Call {
            id: text("id"),
            name: text("name"),
            arguments: block["input"].to_string(),
        }),
        _ => return None,
    }
    Some(Entry::Answered {
        text: said,
        thinking,
        calls,
        tokens: Tokens::default(),
    })
}

/// A block of what the tools gave.
fn returned(block: &Value) -> Option<Entry> {
    let call = block["tool_use_id"].as_str()?.to_owned();
    let content = &block["content"];
    let picture = blocks(content).any(|one| one["type"] == "image");
    Some(Entry::Returned {
        call,
        text: words(content),
        picture: picture.then(|| Picture {
            file: String::new(),
            mime: String::new(),
        }),
    })
}
