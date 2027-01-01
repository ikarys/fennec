//! Tokens spent by a conversation, all its sessions together: one short line an exchange, quick to add up.

use std::fs::OpenOptions;
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use fennec_core::conversation::Usage;
use rustix::fs::OFlags;
use serde::{Deserialize, Serialize};

use crate::model::Tokens;

/// Name of the file, in the memory.
const FILE: &str = "tokens.jsonl";

/// Most bytes read of it: hundreds of thousands of exchanges.
const LONGEST: u64 = 32_000_000;

/// About how many tokens go with the entries of a session, in each request.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Around {
    /// The standing rules.
    #[serde(default)]
    pub rules: u64,
    /// The tools, as they are described.
    #[serde(default)]
    pub tools: u64,
}

impl Around {
    /// Both together.
    pub fn total(self) -> u64 {
        self.rules + self.tools
    }
}

/// One exchange.
#[derive(Debug, Serialize, Deserialize)]
struct Exchange {
    /// The session it belongs to.
    session: String,
    /// What it cost.
    #[serde(flatten)]
    tokens: Tokens,
    /// What went with the conversation. An older line does not say it.
    #[serde(flatten)]
    around: Around,
    /// About how many tokens the session holds from now on, when that is not the size of the exchange: it was summed up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    context: Option<u64>,
}

/// Counts an exchange.
pub fn add(memory: &Path, session: &str, tokens: Tokens, around: Around) -> io::Result<()> {
    write(
        memory,
        &Exchange {
            session: session.into(),
            tokens,
            around,
            context: None,
        },
    )
}

/// Tells that a session now holds about this many tokens.
pub fn shrink(memory: &Path, session: &str, around: Around, context: u64) -> io::Result<()> {
    write(
        memory,
        &Exchange {
            session: session.into(),
            tokens: Tokens::default(),
            around,
            context: Some(context),
        },
    )
}

/// Adds a line.
fn write(memory: &Path, exchange: &Exchange) -> io::Result<()> {
    let mut line = serde_json::to_vec(exchange)?;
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
    let kept = read(&memory.join(FILE)).ok()?;
    let mut usage = Usage::default();
    for Exchange {
        session: owner,
        tokens,
        context,
        ..
    } in exchanges(&kept)
    {
        usage.input += tokens.read;
        usage.output += tokens.written;
        if let Some(reused) = tokens.reused {
            usage.told += tokens.read;
            usage.reused += reused.min(tokens.read);
        }
        if session.is_none_or(|session| session == owner) {
            usage.context = context.unwrap_or(tokens.total());
        }
    }
    Some(usage)
}

/// What goes with the entries of a session, as its last exchange said it.
pub(super) fn around(memory: &Path, session: &str) -> Around {
    let kept = read(&memory.join(FILE)).unwrap_or_default();
    let of_session = exchanges(&kept).filter(|one| one.session == session);
    of_session.last().map(|one| one.around).unwrap_or_default()
}

/// The exchanges of the file. A line that is not one is skipped.
fn exchanges(kept: &str) -> impl Iterator<Item = Exchange> {
    kept.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
}

/// Reads a file of the memory from outside the sandbox. What runs inside could have put anything in its place: a link to a file of
/// the user, a device without an end, a pipe that nobody fills.
pub fn read(path: &Path) -> io::Result<String> {
    let careful = OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(i32::try_from(careful.bits()).unwrap_or_default())
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut kept = Vec::new();
    file.take(LONGEST).read_to_end(&mut kept)?;
    Ok(String::from_utf8_lossy(&kept).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_added_up_but_the_context_is_the_one_of_the_session() {
        let memory = tempfile::tempdir().unwrap();
        assert_eq!(total(memory.path(), None), None);
        for (session, read, written) in [("a", 10, 1), ("a", 20, 2), ("b", 5, 5)] {
            let tokens = Tokens {
                read,
                written,
                ..Tokens::default()
            };
            add(memory.path(), session, tokens, Around::default()).unwrap();
        }
        let usage = |context| Usage {
            input: 35,
            output: 8,
            context,
            ..Usage::default()
        };
        assert_eq!(total(memory.path(), Some("a")), Some(usage(22)));
        assert_eq!(total(memory.path(), None), Some(usage(10)));
    }

    #[test]
    fn a_session_that_was_summed_up_holds_less_and_cost_the_same() {
        let memory = tempfile::tempdir().unwrap();
        let around = Around { rules: 3, tools: 4 };
        let tokens = Tokens {
            read: 90,
            written: 10,
            ..Tokens::default()
        };
        add(memory.path(), "a", tokens, around).unwrap();
        shrink(memory.path(), "a", around, 12).unwrap();
        let usage = total(memory.path(), Some("a")).unwrap();
        assert_eq!((usage.input, usage.output, usage.context), (90, 10, 12));
        assert_eq!(super::around(memory.path(), "a"), around);
        assert_eq!(super::around(memory.path(), "b"), Around::default());
    }

    #[test]
    fn what_was_reused_is_measured_against_what_tells_it() {
        let memory = tempfile::tempdir().unwrap();
        // The last one claims more than it read.
        for (read, reused) in [(100, None), (50, Some(0)), (60, Some(45)), (10, Some(99))] {
            let tokens = Tokens {
                read,
                reused,
                ..Tokens::default()
            };
            add(memory.path(), "a", tokens, Around::default()).unwrap();
        }
        let usage = total(memory.path(), None).unwrap();
        assert_eq!((usage.input, usage.told, usage.reused), (220, 120, 55));
    }

    #[test]
    fn a_line_from_before_is_still_read() {
        let memory = tempfile::tempdir().unwrap();
        let line = r#"{"session":"a","read":7,"written":1}"#;
        std::fs::write(memory.path().join(FILE), line).unwrap();
        assert_eq!(total(memory.path(), Some("a")).unwrap().context, 8);
        assert_eq!(super::around(memory.path(), "a"), Around::default());
    }

    #[test]
    fn only_a_real_file_is_read() {
        let memory = tempfile::tempdir().unwrap();
        for target in ["/dev/zero", "/etc/hostname"] {
            let file = memory.path().join(FILE);
            std::os::unix::fs::symlink(target, &file).unwrap();
            assert_eq!(total(memory.path(), None), None, "{target}");
            std::fs::remove_file(file).unwrap();
        }
        std::fs::create_dir(memory.path().join(FILE)).unwrap();
        assert_eq!(total(memory.path(), None), None);
    }
}
