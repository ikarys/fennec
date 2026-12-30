//! Commands run on the machine of the user, outside of the sandbox: only with their word, and as they see them.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::mcp::Lent;

/// What the agent calls the tool that asks for one.
pub const TOOL: &str = "run_on_machine";
/// The copy of the agent, as it calls it. Nothing else has this path: outside of the sandbox it is elsewhere.
const WORK: &str = "/work";
/// Programs that ask for a password: only a terminal can.
const ASKING: [&str; 3] = ["sudo", "doas", "su"];
/// Marks that write a line in another order than it is read.
const REORDERING: [char; 11] = [
    '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}',
    '\u{2067}', '\u{2068}', '\u{2069}',
];

/// A command that waits for the word of the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Errand {
    /// Names it: a word given for another one is not for this one.
    pub number: u64,
    /// The command, exactly as it will run.
    pub command: String,
    /// Why the agent wants it, "" when it does not say.
    pub why: String,
    /// It asks for a password: it can only run in a terminal.
    pub by_hand: bool,
    /// The user can allow it for the whole session.
    pub repeats: bool,
}

/// What the user says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Word {
    /// Run it, this time.
    Run,
    /// Run it, and the same one again without asking, in this session.
    Session,
    /// The user runs it in their terminal: the agent does not see what it gives.
    Terminal,
    /// Do not run it.
    Refuse,
}

/// The tool, as the agent is told of it.
pub fn lent() -> Lent {
    Lent {
        name: TOOL.into(),
        about: "Runs a bash command on the user's own machine, outside of your sandbox, once they allowed it: they see \
                the command and your reason, and you read what it prints. Only for what your sandbox cannot do: look at \
                or change their system, their programs, their services, files outside of /work. Never ask them to run a \
                command and to paste what it gives: use this. It starts in their folder, with their rights; a path in \
                /work is replaced by where your copy is. One command at a time, that ends by itself, asks nothing and \
                leaves nothing running. With sudo, they run it in a terminal of theirs and you do not see what it \
                gives. When they refuse, do without it."
            .into(),
        takes: json!({
            "type": "object",
            "properties": {
                "command": { "type": "string" },
                "why": { "type": "string", "description": "What it is for, in the user's language, under twelve words" },
            },
            "required": ["command", "why"],
        }),
    }
}

/// Whether a command does what it looks like: nothing in it moves the cursor, ends a paste or hides a part of it.
pub fn is_plain(command: &str) -> bool {
    !command
        .chars()
        .any(|c| (c.is_control() && !matches!(c, '\n' | '\t')) || REORDERING.contains(&c))
}

/// Whether a command asks for a password.
pub fn is_by_hand(command: &str) -> bool {
    let mut words = command.split(|c: char| c.is_whitespace() || ";&|()`\"'".contains(c));
    words.any(|word| {
        word.rsplit('/')
            .next()
            .is_some_and(|name| ASKING.contains(&name))
    })
}

/// A command of the agent with the real place of its copy, `work`, instead of the one it has in the sandbox.
pub fn outside(command: &str, work: &str) -> String {
    let in_name = |c: char| c.is_alphanumeric() || "_-.".contains(c);
    // It goes in the command as it is: a sign the shell reads would change what it does.
    if !work.chars().all(|c| in_name(c) || c == '/') {
        return command.into();
    }
    let (mut out, mut rest) = (String::with_capacity(command.len()), command);
    while let Some(at) = rest.find(WORK) {
        let (before, after) = (&rest[..at], &rest[at + WORK.len()..]);
        out.push_str(before);
        let last = out.chars().next_back();
        let starts = !last.is_some_and(|c| in_name(c) || "/~}*".contains(c));
        let ends = !after.starts_with(in_name);
        out.push_str(if starts && ends { work } else { WORK });
        rest = after;
    }
    out + rest
}

/// What there is to run in a block of the chat. After a `$` it is a command, and the lines without one are what it gave.
pub fn typed(block: &str) -> String {
    let block = block.trim();
    if !block.starts_with("$ ") {
        return block.into();
    }
    let mut goes_on = false;
    let lines = block.lines().filter_map(|line| {
        let command = line.strip_prefix("$ ").or(goes_on.then_some(line));
        goes_on = command.is_some_and(|command| command.ends_with('\\'));
        command
    });
    lines.collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_is_where_it_really_is() {
        let real = |command| outside(command, "/home/me/c_1/work");
        assert_eq!(
            real("cd /work; bash /work/models/x/install.sh"),
            "cd /home/me/c_1/work; bash /home/me/c_1/work/models/x/install.sh"
        );
        assert_eq!(real("X=/work\"/a\""), "X=/home/me/c_1/work\"/a\"");
        for other in [
            "/workspace",
            "/srv/work",
            "~/work/a",
            "/work-2",
            "$HOME/work",
            "${X}/work",
        ] {
            assert_eq!(real(other), other);
        }
        assert_eq!(outside("cd /work", "/home/m e/work"), "cd /work");
    }

    #[test]
    fn a_command_that_hides_something_is_not_plain() {
        assert!(is_plain("printf 'é'\n\tls"));
        for hidden in ["ls\r", "ls\u{1b}[201~", "ls \u{202e}x", "ls\u{7f}"] {
            assert!(!is_plain(hidden), "{hidden:?}");
        }
    }

    #[test]
    fn a_password_needs_a_terminal() {
        assert!(is_by_hand("sudo apt update") && is_by_hand("a && /usr/bin/sudo b"));
        assert!(is_by_hand("x=$(sudo cat a)"));
        assert!(!is_by_hand("pseudo a") && !is_by_hand("cat sudo.txt"));
    }

    #[test]
    fn a_block_is_typed_without_its_prompt_nor_what_it_gave() {
        assert_eq!(typed("ls\npwd\n"), "ls\npwd");
        assert_eq!(
            typed("$ ls \\\n  -l\ntotal 0\n$ pwd\n/home"),
            "ls \\\n  -l\npwd"
        );
    }
}
