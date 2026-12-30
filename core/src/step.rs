//! What the agent does between a request and its answer.

use serde::{Deserialize, Serialize};

use crate::text::clip;

/// What the engine calls the moments the model thinks.
pub const THINK: &str = "think";
/// What the engine calls the summing up of a conversation that got too long.
pub const COMPACT: &str = "compact";

/// Most bytes of text kept of a detail.
const LONGEST: usize = 64 * 1024;

/// What a step came to, for its line in the log.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "gave", rename_all = "snake_case")]
pub enum Gave {
    /// Nothing worth a word.
    #[default]
    Nothing,
    /// Lines read, or places found.
    Counted {
        /// How many.
        count: usize,
    },
    /// A file is not the same any more.
    Changed {
        /// Path from the folder of the work, absolute when it is elsewhere.
        path: String,
        /// Lines written.
        added: usize,
        /// Lines taken away.
        removed: usize,
    },
    /// A command ended by itself.
    Exit {
        /// Its exit code, none when a signal ended it.
        code: Option<i32>,
    },
    /// A command was ended before its end: it took too long, or printed too much.
    Cut,
    /// It could not be done.
    Refused,
    /// The user stopped it.
    Stopped,
}

/// What a step shows once it is opened.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Detail {
    /// What it was used on, whole: the command, the path, the words searched.
    pub title: String,
    /// How its text reads.
    pub form: Form,
    /// Its text, without its middle when it is long.
    pub text: String,
    /// What was seen or made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<Shot>,
}

/// How the text of a detail reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    /// As it is.
    #[default]
    Plain,
    /// The changes of a file.
    Diff,
    /// What a command printed.
    Output,
    /// What the model thought.
    Thought,
}

/// A picture that travels with its detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shot {
    /// Its type, like `image/png`.
    pub mime: String,
    /// Its bytes, in base64.
    pub data: String,
}

impl Detail {
    /// A text to show, kept short enough for a page.
    pub fn new(form: Form, text: &str) -> Self {
        Self {
            form,
            text: clip(text, LONGEST),
            ..Self::default()
        }
    }
}
