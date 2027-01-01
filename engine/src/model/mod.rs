//! The model: what is asked of it, what it answers, and how that can go wrong.

pub mod arguments;
pub mod local;
pub mod looping;
#[cfg(test)]
pub mod testing;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Something that answers a prompt. Tests put a script in its place.
pub trait Model {
    /// Asks for one answer. `hear` is given each piece of it as it is written.
    fn answer(
        &self,
        prompt: &Prompt<'_>,
        hear: &mut dyn FnMut(Piece<'_>),
    ) -> Result<Answer, Failure>;
}

/// A piece of an answer being written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece<'a> {
    /// Of what it says.
    Text(&'a str),
    /// Of what it thinks.
    Thought(&'a str),
    /// It starts to write what this tool is given.
    Call(&'a str),
}

/// One request to the model.
#[derive(Debug, Clone, Copy)]
pub struct Prompt<'a> {
    /// The standing rules.
    pub rules: &'a str,
    /// The conversation, in the form of the chat API.
    pub messages: &'a [Value],
    /// The tools it can call, in the form of the chat API.
    pub tools: &'a Value,
    /// The most tokens it can write.
    pub room: u32,
}

/// What the model answered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    /// What it says.
    pub text: String,
    /// What it thought first.
    pub thinking: String,
    /// The tools it calls.
    pub calls: Vec<Call>,
    /// How it ended.
    pub ending: Ending,
    /// What it cost.
    pub tokens: Tokens,
}

/// A tool the model calls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    /// What its result is matched with.
    pub id: String,
    /// The tool.
    pub name: String,
    /// What it is given, in JSON, as the model wrote it.
    pub arguments: String,
}

/// How an answer ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Ending {
    /// The model was done.
    #[default]
    Whole,
    /// It had no room left.
    Cut,
    /// The connection was lost midway.
    Broken,
    /// It was repeating itself, and was stopped.
    Looping,
}

/// Tokens of one exchange, as the server counted them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tokens {
    /// The whole prompt, reused parts included.
    pub read: u64,
    /// The answer, thoughts included.
    pub written: u64,
    /// The part of the prompt the server did not read again. `None` in what was written before it was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reused: Option<u64>,
}

impl Tokens {
    /// Size of the exchange.
    pub fn total(self) -> u64 {
        self.read + self.written
    }
}

/// Why there is no answer at all.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    /// The conversation does not fit in the model.
    #[error("the conversation is too long for the model")]
    Full,
    /// The server does not want this request: trying again changes nothing.
    #[error("{0}")]
    Refused(String),
    /// The server did not answer. It may the next time.
    #[error("{0}")]
    Unreachable(String),
}
