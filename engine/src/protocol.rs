//! What goes in and out of the engine: one request in a file, then reports in JSON, one a line.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One turn to run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// What the user, or Fennec, says.
    pub prompt: String,
    /// The standing rules.
    pub rules: String,
    /// The model that answers.
    pub model: Served,
    /// Where a model that makes pictures answers, when one runs.
    pub pictures: Option<String>,
    /// The session to go on with. An unknown one starts a new one.
    pub session: Option<String>,
    /// How much of it still holds, in bytes, when the user went back. A new one then starts from that.
    pub session_length: Option<u64>,
    /// What was said before, for a session that turns out to be unknown.
    pub past: Option<String>,
    /// It may run commands.
    pub shell: bool,
    /// The folder it works in.
    pub work: PathBuf,
    /// Where sessions are kept.
    pub memory: PathBuf,
}

/// The model, as its server runs it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Served {
    /// Address of its API, like `http://127.0.0.1:8000/v1`.
    pub url: String,
    /// Its name there.
    pub id: String,
    /// How many tokens it holds.
    pub context: u64,
    /// It can look at pictures.
    pub sees: bool,
    /// Added to each request as it is: how long it thinks, for one.
    pub settings: Value,
}

/// What the engine says while it works.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "report", rename_all = "snake_case")]
pub enum Report {
    /// The session it writes to. Said first.
    Session {
        /// Its name.
        id: String,
    },
    /// It uses a tool.
    Step {
        /// Which one, then what it is used on.
        text: String,
    },
    /// Some work ended.
    Spent {
        /// Which kind.
        on: Work,
        /// How long it took, in milliseconds.
        ms: u64,
    },
    /// The turn is over, with this answer.
    Answer {
        /// What it says to the user.
        text: String,
    },
    /// The turn is over without an answer.
    Failed {
        /// Why.
        why: String,
    },
}

/// The kinds of work whose time is followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Work {
    /// The model answers.
    Model,
    /// A tool runs.
    Tool,
    /// The conversation is summed up to make room.
    Compaction,
}
