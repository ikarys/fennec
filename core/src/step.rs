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

/// One thing the agent did, as the log keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Step {
    /// It said something, then went on.
    Said {
        /// Its words.
        said: String,
    },
    /// It used a tool, thought, or summed up the conversation.
    Used(Used),
    /// All that conversations kept of a step before its result was known: the tool, then what it was used on.
    Name(String),
}

/// A step that is over. What there is to see of it is kept apart, under its number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Used {
    /// Its number, never used twice in a conversation.
    pub id: u64,
    /// The tool, then what it was used on.
    pub what: String,
    /// How long it took, in milliseconds.
    pub ms: u64,
    /// What it came to.
    #[serde(flatten)]
    pub gave: Gave,
}

/// What an answer took.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Took {
    /// From the request to the answer, in milliseconds.
    pub ms: u64,
    /// Tokens the model wrote, thoughts and calls included.
    pub tokens: u64,
    /// How long it wrote, in milliseconds: from the first token of each answer to its end.
    pub writing: u64,
}

impl Step {
    /// Its number, when it has something to show.
    pub fn id(&self) -> Option<u64> {
        match self {
            Self::Used(used) => Some(used.id),
            Self::Said { .. } | Self::Name(_) => None,
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_read_back_as_they_were_written_old_names_included() {
        let used = Used {
            id: 3,
            what: "edit /work/a".into(),
            ms: 12,
            gave: Gave::Changed {
                path: "a".into(),
                added: 1,
                removed: 0,
            },
        };
        let plain = Used {
            gave: Gave::Nothing,
            ..used.clone()
        };
        let steps = vec![
            Step::Name("read a".into()),
            Step::Said { said: "So.".into() },
            Step::Used(used),
            Step::Used(plain),
        ];
        let kept = serde_json::to_string(&steps).unwrap();
        assert!(kept.starts_with(r#"["read a",{"said":"So."},{"id":3,"#));
        assert_eq!(serde_json::from_str::<Vec<Step>>(&kept).unwrap(), steps);
        assert_eq!(steps[2].id(), Some(3));
    }
}
