//! Commands run on the machine of the user, outside of the sandbox: only with their word, and as they see them.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::filing::obeyed;
use crate::mcp::Lent;
use crate::view::pick::Pick;

/// What the agent calls the tool that asks for one.
pub const TOOL: &str = "run_on_machine";
/// The copy of the agent, as it calls it. Nothing else has this path: outside of the sandbox it is elsewhere.
const WORK: &str = "/work";
/// Programs that ask for a password: only a terminal can.
const ASKING: [&str; 3] = ["sudo", "doas", "su"];
/// Names whose content runs, or is obeyed, on the machine without a word: hooks, and settings of editors and agents.
const LOADED: [&str; 10] = [
    ".git",
    ".githooks",
    ".husky",
    ".envrc",
    ".vscode",
    ".idea",
    ".codex",
    ".cursor",
    ".mcp.json",
    "gemini.md",
];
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
    /// The user can allow, with it, the same programs with any arguments, for the whole session.
    pub programs: bool,
    /// The user can allow, with it, every command, for the whole session.
    pub all: bool,
    /// The user can allow, with it, all that is without risk.
    pub fences: bool,
    /// The name of the server it starts, "" for a command that ends by itself.
    pub server: String,
}

/// Who gives the word for the commands of a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Leave {
    /// The user, each time.
    Ask,
    /// Nobody, for one that runs behind the fence. The user, for the others.
    Fenced,
}

impl Leave {
    /// The choices, for the menu.
    pub fn picks(self) -> Vec<Pick> {
        let all = [
            (Self::Ask, "ask", "Commands: ask me each time"),
            (Self::Fenced, "fenced", "Commands: ask me when it is risky"),
        ];
        all.map(|(one, value, label)| Pick::new(value, label, one == self))
            .into()
    }
}

/// What the user says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Word {
    /// Run it, this time.
    Run,
    /// Run it, and the same one again without asking, in this session.
    Session,
    /// Run it, and the same programs again, whatever their arguments, without asking, in this session.
    Programs,
    /// Run it, and every command without asking, in this session.
    All,
    /// Run it, and from now on those without risk without asking, in this session.
    Fence,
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
                leaves nothing running, save a server: see `server`. With sudo, they run it in a terminal of theirs and you do not see what it \
                gives. When they refuse, do without it. They may let you run without asking what is without risk: it \
                then runs behind a fence, and what it prints says so."
            .into(),
        takes: json!({
            "type": "object",
            "properties": {
                "command": { "type": "string" },
                "why": { "type": "string", "description": "What it is for, in the user's language, under twelve words" },
                "server": { "type": "string", "description": "For a command that goes on, such as `npm run dev`: a short name \
                            for it. It starts in their folder, stays with their project behind a button that starts and \
                            stops it, and you read its address. Only what is in their folder is served, not your copy" },
                "beyond": { "type": "boolean", "description": "True after a fenced run was blocked or wrong: asks them to run it \
                            without the fence. `why` then says what it needs" },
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

/// Whether what is behind this name stays as the user left it, whatever a command does without their word.
pub fn is_loaded(name: &str) -> bool {
    obeyed(name) || LOADED.contains(&name.to_lowercase().as_str())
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

/// Words that start a compound, not a program: their first word says nothing of what runs.
const COMPOUNDS: &[&str] = &[
    "if", "then", "else", "elif", "fi", "do", "done", "while", "until", "for", "select", "case",
    "esac",
];
/// Programs whose arguments are the program: a script, a word, a command taken from a list.
const EVALUATORS: &[&str] = &[
    "sh", "bash", "dash", "zsh", "fish", "ksh", "eval", "exec", "source", ".", "xargs", "find",
    "watch",
];

/// What a command is apart from its arguments: the program of each part, joined by what joins them
/// (`ls -t | head -5` and `ls -lt | head -20` are both `ls|head`). `None` when an argument can hide a
/// program: a substitution, a shell or an evaluator, a leading assignment, a compound. The arguments
/// stay free, so a grant of this shape is the user saying the programs are known, whatever they read.
pub fn shape(command: &str) -> Option<String> {
    // Each part: what joins it to the one before, and its text. The first has no join.
    let mut parts: Vec<(&str, String)> = Vec::new();
    let mut segment = String::new();
    let mut join: &str = "";
    let mut quoted = '\0';
    let mut escaped = false;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        if escaped {
            segment.push(c);
            escaped = false;
            continue;
        }
        if quoted != '\0' {
            segment.push(c);
            if c == quoted {
                quoted = '\0';
            }
            continue;
        }
        let split = match c {
            '\\' => {
                segment.push(c);
                escaped = true;
                None
            }
            '\'' | '"' => {
                quoted = c;
                segment.push(c);
                None
            }
            '`' | '(' | ')' => return None,
            '$' if chars.peek() == Some(&'(') => return None,
            '\n' => Some("\n"),
            ';' => Some(";"),
            '&' if chars.peek() == Some(&'&') => {
                chars.next();
                Some("&&")
            }
            '&' if !segment.trim_end().ends_with(['>', '<']) => Some("&"),
            '|' if chars.peek() == Some(&'|') => {
                chars.next();
                Some("||")
            }
            '|' => Some("|"),
            _ => {
                segment.push(c);
                None
            }
        };
        if let Some(op) = split {
            parts.push((join, std::mem::take(&mut segment)));
            join = op;
        }
    }
    if quoted != '\0' || escaped {
        return None;
    }
    parts.push((join, segment));
    let mut out = String::new();
    for (join, text) in parts {
        out.push_str(join);
        out.push_str(&program_of(&text)?);
    }
    Some(out)
}

/// The program a segment runs, or `None` when its first word is not one.
fn program_of(segment: &str) -> Option<String> {
    let mut words = words_of(segment);
    let mut first = words.next()?;
    loop {
        if first == "!" || first == "time" || first == "command" {
            first = words.next()?;
        } else if is_assignment(&first) {
            // A leading assignment sets the program's place: `PATH=x ls` is not `ls`.
            return None;
        } else {
            break;
        }
    }
    if COMPOUNDS.contains(&first.as_str()) || EVALUATORS.contains(&first.as_str()) {
        return None;
    }
    Some(first.rsplit('/').next().unwrap_or(&first).to_owned())
}

/// A leading `NAME=value`: the name is a shell name, the value follows its `=`.
fn is_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    let mut name = name.chars();
    name.next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The words of a segment, quotes and escapes taken as they are written.
fn words_of(segment: &str) -> impl Iterator<Item = String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = '\0';
    let mut escaped = false;
    let mut in_word = false;
    for c in segment.chars() {
        if escaped {
            word.push(c);
            escaped = false;
            continue;
        }
        if quoted != '\0' {
            if c == quoted {
                quoted = '\0';
            } else {
                word.push(c);
            }
            in_word = true;
            continue;
        }
        match c {
            '\\' => {
                in_word = true;
                escaped = true;
            }
            '\'' | '"' => {
                quoted = c;
                in_word = true;
            }
            c if c.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            c => {
                word.push(c);
                in_word = true;
            }
        }
    }
    if in_word {
        words.push(word);
    }
    words.into_iter()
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
    fn a_shape_keeps_the_programs_and_lets_the_arguments_go() {
        assert_eq!(shape("ls -t | head -5").as_deref(), Some("ls|head"));
        assert_eq!(shape("ls -lt | head -20").as_deref(), Some("ls|head"));
        assert_eq!(shape("/usr/bin/ls -l").as_deref(), Some("ls"));
        assert_eq!(
            shape("cd /home/me/x && ls -t | head -5 && python3 -c 'print(1; 2)'").as_deref(),
            Some("cd&&ls|head&&python3")
        );
        assert_eq!(shape("ls 2>&1 | head").as_deref(), Some("ls|head"));
        assert_eq!(shape("python3 script.py").as_deref(), Some("python3"));
        assert_eq!(shape("timeout 5 ls").as_deref(), Some("timeout"));
        assert_eq!(shape("time ls").as_deref(), Some("ls"));
    }

    #[test]
    fn a_shape_is_none_when_an_argument_can_hide_a_program() {
        for hidden in [
            "echo $(ls)",
            "echo `ls`",
            "bash -c 'ls'",
            "sh script.sh",
            "eval ls",
            "find . -exec ls \\;",
            "xargs ls",
            "PATH=/x ls",
            "if ls; then echo yes; fi",
            "ls &&",
            "ls 'unterminated",
        ] {
            assert_eq!(shape(hidden), None, "{hidden:?}");
        }
        assert_eq!(shape("ls"), Some("ls".into()));
    }

    #[test]
    fn a_command_that_hides_something_is_not_plain() {
        assert!(is_plain("printf 'é'\n\tls"));
        for hidden in ["ls\r", "ls\u{1b}[201~", "ls \u{202e}x", "ls\u{7f}"] {
            assert!(!is_plain(hidden), "{hidden:?}");
        }
    }

    #[test]
    fn what_runs_or_is_obeyed_by_itself_is_known_by_its_name() {
        for name in [".git", ".husky", "AGENTS.md", ".claude", "Gemini.md"] {
            assert!(is_loaded(name), "{name}");
        }
        assert!(!is_loaded("Makefile") && !is_loaded(".gitignore") && !is_loaded("git"));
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
