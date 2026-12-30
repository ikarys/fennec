//! What goes in and out of the engine: one request in a file, then reports in JSON, one a line. Two of them have
//! an answer, one line of JSON on its input: `Between`, a string or `null`, and `Call`, a `Returned`.

use std::path::PathBuf;

use fennec_core::mcp::Lent;
use fennec_core::step::{Detail, Gave, Shot};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// One turn to run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// What the user, or Fennec, says. `None` to only sum the conversation up.
    pub prompt: Option<String>,
    /// The standing rules.
    pub rules: String,
    /// The model that answers.
    pub model: Served,
    /// The model that makes pictures, when there is one.
    pub painter: Option<Painter>,
    /// The session to go on with. An unknown one starts a new one.
    pub session: Option<String>,
    /// How much of it still holds, in bytes, when the user went back. A new one then starts from that.
    pub session_length: Option<u64>,
    /// What was said before, for a session that turns out to be unknown.
    pub past: Option<String>,
    /// It may run commands.
    pub shell: bool,
    /// Tools it has to ask for with `Call`.
    pub lent: Vec<Lent>,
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

/// A model that makes pictures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Painter {
    /// Address of its API, like `http://127.0.0.1:8000/v1`.
    pub url: String,
    /// Its name there.
    pub id: String,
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
    /// The model was asked, and has not written anything yet: its server loads it, is busy or reads the prompt.
    Waiting {
        /// About how many tokens the prompt holds.
        tokens: u64,
    },
    /// It says something, a piece at a time.
    Said {
        /// What comes after what it said so far.
        text: String,
    },
    /// It writes what a tool will be given, which can be long.
    Preparing {
        /// The tool.
        tool: String,
    },
    /// It starts to do something: `Done` says how it ended, before anything else starts.
    Step {
        /// The tool, then what it is used on. Thinking and summing up are steps too.
        text: String,
    },
    /// What the step that runs has to show so far, in place of what it had: the end of it when it is long.
    Printed {
        /// In its words.
        text: String,
    },
    /// The step that ran is over.
    Done {
        /// How long it took, in milliseconds.
        ms: u64,
        /// What it came to.
        gave: Gave,
        /// What there is to see of it.
        detail: Detail,
    },
    /// Its tools are done and the model is about to go on: it waits to be told what the user said meanwhile.
    Between,
    /// It asks for a lent tool to be used, and waits for what it gives.
    Call {
        /// The tool.
        tool: String,
        /// What it is given.
        args: Map<String, Value>,
    },
    /// The model ended an answer.
    Wrote {
        /// Tokens it wrote, thoughts and calls included.
        tokens: u64,
        /// How long it took from the first one, in milliseconds.
        ms: u64,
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

/// What a lent tool gave.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Returned {
    /// What it says.
    pub text: String,
    /// What it shows.
    pub picture: Option<Shot>,
    /// The exit code, for a command that ran.
    pub exit: Option<i32>,
    /// It could not be done: the text says why.
    pub failed: bool,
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
