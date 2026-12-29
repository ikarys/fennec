//! Tokens spent by a conversation, all its sessions together: one short line an exchange, quick to add up.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use fennec_core::conversation::Usage;
use serde::{Deserialize, Serialize};

use crate::model::Tokens;

/// Name of the file, in the memory.
const FILE: &str = "tokens.jsonl";

/// One exchange.
#[derive(Debug, Serialize, Deserialize)]
struct Exchange {
    /// The session it belongs to.
    session: String,
    /// What it cost.
    #[serde(flatten)]
    tokens: Tokens,
}

/// Counts an exchange.
pub(super) fn add(memory: &Path, session: &str, tokens: Tokens) -> io::Result<()> {
    let mut line = serde_json::to_vec(&Exchange {
        session: session.into(),
        tokens,
    })?;
    line.push(b'\n');
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(memory.join(FILE))?
        .write_all(&line)
}

/// Adds up everything spent in this memory. The context is the last exchange of `session`, of any when not given.
///
/// `None` when the engine never ran here.
pub fn total(memory: &Path, session: Option<&str>) -> Option<Usage> {
    let kept = fs::read_to_string(memory.join(FILE)).ok()?;
    let exchanges = kept
        .lines()
        .filter_map(|line| serde_json::from_str::<Exchange>(line).ok());
    let mut usage = Usage::default();
    for Exchange {
        session: owner,
        tokens,
    } in exchanges
    {
        usage.input += tokens.read;
        usage.output += tokens.written;
        if session.is_none_or(|session| session == owner) {
            usage.context = tokens.total();
        }
    }
    Some(usage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_added_up_but_the_context_is_the_one_of_the_session() {
        let memory = tempfile::tempdir().unwrap();
        assert_eq!(total(memory.path(), None), None);
        for (session, read, written) in [("a", 10, 1), ("a", 20, 2), ("b", 5, 5)] {
            add(memory.path(), session, Tokens { read, written }).unwrap();
        }
        let usage = |context| Usage {
            input: 35,
            output: 8,
            context,
        };
        assert_eq!(total(memory.path(), Some("a")), Some(usage(22)));
        assert_eq!(total(memory.path(), None), Some(usage(10)));
    }
}
