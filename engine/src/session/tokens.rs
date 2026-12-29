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
    let kept = read(&memory.join(FILE)).ok()?;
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

/// Reads the file from outside the sandbox. What runs inside could have put anything in its place: a link to a file of
/// the user, a device without an end, a pipe that nobody fills.
fn read(path: &Path) -> io::Result<String> {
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
