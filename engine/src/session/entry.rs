//! What a session is made of.

use serde::{Deserialize, Serialize};

use crate::model::{Answer, Call, Tokens};

/// One thing that happened. The log only grows: an entry is never changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Entry {
    /// The user asked something.
    Asked {
        /// In these words.
        text: String,
    },
    /// The engine itself told the model something.
    Nudged {
        /// In these words.
        text: String,
    },
    /// The model answered.
    Answered {
        /// What it said.
        text: String,
        /// What it thought first.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        thinking: String,
        /// The tools it called.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        calls: Vec<Call>,
        /// Size of the exchange.
        tokens: Tokens,
    },
    /// A tool gave its result.
    Returned {
        /// The call it answers.
        call: String,
        /// What the model reads.
        text: String,
        /// What the model sees.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        picture: Option<Picture>,
    },
    /// All that comes before was replaced by a summary.
    Compacted {
        /// What the model reads instead.
        text: String,
    },
}

/// A picture kept beside the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    /// Its file, in the folder of the pictures.
    pub file: String,
    /// Its type, like `image/png`.
    pub mime: String,
}

impl From<Answer> for Entry {
    fn from(answer: Answer) -> Self {
        Self::Answered {
            text: answer.text,
            thinking: answer.thinking,
            calls: answer.calls,
            tokens: answer.tokens,
        }
    }
}
