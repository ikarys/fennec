//! Says in plain words what the engine is doing.

use serde::Serialize;

use crate::step::{COMPACT, THINK};
use crate::text::shorten;
use crate::{machine, mcp};

/// Programs whose `test` command runs tests.
const RUNNERS: [&str; 5] = ["npm", "cargo", "go", "just", "make"];
/// Endings of the pictures an engine can look at.
const PICTURES: [&str; 4] = [".png", ".jpg", ".jpeg", ".webp"];

/// Longest command shown on the line of its step.
const COMMAND_WIDTH: usize = 100;

/// What a step is for: how it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The model thinks.
    Think,
    /// The conversation is summed up.
    Compact,
    /// A file, a folder or a page is read.
    Read,
    /// Something is looked for.
    Search,
    /// A file is written.
    Write,
    /// Tests run.
    Test,
    /// A command runs.
    Run,
    /// A page or a picture is looked at.
    Look,
    /// A picture is made.
    Draw,
    /// Another program is asked to do something.
    Ask,
}

/// A step in words, while it runs and once it is over.
#[derive(Debug, PartialEq, Eq)]
pub struct Doing<'a> {
    /// What it is for.
    pub kind: Kind,
    /// While it runs: "Reading".
    pub during: &'a str,
    /// Once over: "Read".
    pub after: &'a str,
    /// What it is used on, as it was written. "" when the words say it all.
    pub on: String,
    /// All of it in a few words, for a line that stands alone, when it is not `during` and `on`.
    brief: Option<String>,
}

impl<'a> Doing<'a> {
    /// Words that say it all.
    fn whole(kind: Kind, during: &'a str, after: &'a str) -> Self {
        Self::on(kind, during, after, String::new())
    }

    /// Words about something.
    fn on(kind: Kind, during: &'a str, after: &'a str, on: String) -> Self {
        Self {
            kind,
            during,
            after,
            on,
            brief: None,
        }
    }

    /// Another line for when it stands alone.
    fn brief(self, words: impl Into<String>) -> Self {
        Self {
            brief: Some(words.into()),
            ..self
        }
    }

    /// Reads a step of the engine: a tool, then what it is used on.
    pub fn of(step: &'a str) -> Self {
        let (tool, what) = step.split_once(' ').unwrap_or((step, ""));
        let path = what.trim_end_matches('/');
        let name = path.rsplit('/').next().unwrap_or_default();
        let here = path.strip_prefix("/work/").unwrap_or(path).to_owned();
        match tool {
            // First: its server can have any name.
            _ if mcp::parts(tool).is_some() => {
                let (server, asked) = mcp::parts(tool).unwrap_or_default();
                let on = format!("{server}: {asked} {what}");
                Self::on(Kind::Ask, "Asking", "Asked", on.trim_end().to_owned())
                    .brief(format!("Asking {server}"))
            }
            "shell" | "bash" => command(what),
            machine::TOOL => Self::on(
                Kind::Run,
                "Running on your machine",
                "On your machine",
                shorten(what, COMMAND_WIDTH),
            ),
            "read" if skill_of(path).is_some() => {
                let skill = skill_of(path).unwrap_or_default();
                Self::on(
                    Kind::Read,
                    "Using the skill",
                    "Used the skill",
                    skill.to_owned(),
                )
                .brief(format!("Using the skill {skill}"))
            }
            "read" if is_picture(what) => {
                Self::on(Kind::Look, "Looking at", "Looked at", here).brief("Looking at a picture")
            }
            "read" if ["/work", ".", ""].contains(&path) => Self::whole(
                Kind::Read,
                "Looking around the folder",
                "Looked around the folder",
            ),
            "read" => {
                Self::on(Kind::Read, "Reading", "Read", here).brief(format!("Reading {name}"))
            }
            "write" | "edit" | "patch" if name.is_empty() => {
                Self::whole(Kind::Write, "Writing", "Wrote")
            }
            "write" | "edit" | "patch" => {
                Self::on(Kind::Write, "Writing", "Wrote", here).brief(format!("Writing {name}"))
            }
            "glob" | "grep" => Self::on(Kind::Search, "Looking for", "Looked for", what.to_owned())
                .brief("Searching the files"),
            "agent" => Self::on(
                Kind::Ask,
                "A helper works on",
                "A helper worked on",
                what.to_owned(),
            )
            .brief("A helper works on a part"),
            "draw" => Self::whole(Kind::Draw, "Making a picture", "Made a picture"),
            THINK => Self::whole(Kind::Think, "Thinking", "Thought"),
            COMPACT => Self::whole(
                Kind::Compact,
                "Summing up the conversation",
                "Summed up the conversation",
            ),
            "web_fetch" => {
                Self::on(Kind::Read, "Reading", "Read", what.to_owned()).brief("Reading a web page")
            }
            _ if tool.starts_with("web") => {
                Self::on(Kind::Search, "Looking for", "Looked for", what.to_owned())
                    .brief("Searching the web")
            }
            _ => Self::whole(Kind::Run, step, step),
        }
    }

    /// The same step, while it waits for the word of the user.
    pub fn waiting(self) -> Self {
        Self {
            during: "Waiting for your word to run",
            ..self
        }
        .brief("Waiting for your word")
    }

    /// All of it in one short sentence, while it runs.
    pub fn alone(self) -> String {
        self.brief.unwrap_or_else(|| self.during.to_owned())
    }
}

/// Turns a step of the engine into a short sentence.
pub fn plain(step: &str) -> String {
    Doing::of(step).alone()
}

/// What the model is about to do, while it writes what a tool will be given.
pub fn preparing(tool: &str) -> &'static str {
    match tool {
        "shell" | machine::TOOL => "Writing a command",
        "write" => "Writing a file",
        "edit" => "Writing a change",
        "draw" => "Describing a picture",
        _ if mcp::parts(tool).is_some() => "Writing a request",
        _ => "Choosing what to do",
    }
}

/// What a shell command is for, from the programs it calls.
fn command(command: &str) -> Doing<'static> {
    let words: Vec<&str> = command
        .split(|c: char| c.is_whitespace() || ";&|()".contains(c))
        .filter(|word| !word.is_empty())
        .collect();
    let calls = |program: &str| {
        words
            .iter()
            .any(|word| word.rsplit('/').next() == Some(program))
    };
    if words.iter().rev().skip(1).any(|word| *word == "look") {
        return Doing::whole(Kind::Look, "Looking at the page", "Looked at the page");
    }
    if runs_tests(&words) {
        return Doing::whole(Kind::Test, "Running the tests", "Ran the tests");
    }
    let brief = if calls("curl") {
        "Trying it out"
    } else {
        "Running a command"
    };
    // It is already there: saying so only hides what follows.
    let useful = command.trim().trim_start_matches("cd /work && ");
    Doing::on(Kind::Run, "Running", "Ran", shorten(useful, COMMAND_WIDTH)).brief(brief)
}

/// Whether the words of a command run a test suite.
fn runs_tests(words: &[&str]) -> bool {
    let named = words
        .iter()
        .any(|word| word.contains("unittest") || word.contains("pytest"));
    named
        || words.iter().enumerate().any(|(at, word)| {
            let mut next = words[at + 1..].iter().skip_while(|word| **word == "run");
            RUNNERS.contains(word) && next.next().is_some_and(|word| word.starts_with("test"))
        })
}

/// The skill whose own file is read, `None` for any other file.
fn skill_of(path: &str) -> Option<&str> {
    let inside = path.strip_prefix(crate::skill::ROOT)?.strip_prefix('/')?;
    inside
        .strip_suffix("/SKILL.md")
        .filter(|name| !name.contains('/'))
}

/// Whether a path ends like a picture.
fn is_picture(path: &str) -> bool {
    let path = path.to_lowercase();
    PICTURES.iter().any(|ending| path.ends_with(ending))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_read_like_sentences() {
        for (step, said) in [
            ("shell cd /work && look a.html", "Looking at the page"),
            ("shell python -m unittest -q", "Running the tests"),
            ("shell cd x; npm run test:unit", "Running the tests"),
            ("shell just test", "Running the tests"),
            ("shell /usr/bin/curl -s http://x", "Trying it out"),
            ("shell ls look", "Running a command"),
            ("bash ls", "Running a command"),
            ("webbox__look {}", "Asking webbox"),
            ("run_on_machine nvidia-smi", "Running on your machine"),
            ("read /work/a/shot.PNG", "Looking at a picture"),
            ("read /opt/skills/adr/SKILL.md", "Using the skill adr"),
            ("read /opt/skills/adr/notes/SKILL.md", "Reading SKILL.md"),
            ("read /work", "Looking around the folder"),
            ("read .", "Looking around the folder"),
            ("read /work/a/b.rs", "Reading b.rs"),
            ("write", "Writing"),
            ("edit /work/a.md", "Writing a.md"),
            ("grep foo", "Searching the files"),
            ("webfetch http://x", "Searching the web"),
            ("web_fetch http://x", "Reading a web page"),
            ("think", "Thinking"),
            ("compact", "Summing up the conversation"),
            ("agent Check it", "A helper works on a part"),
            ("draw a fox", "Making a picture"),
            ("Preparing the frame", "Preparing the frame"),
        ] {
            assert_eq!(plain(step), said, "{step}");
        }
    }

    #[test]
    fn a_step_says_what_it_is_used_on() {
        for (step, during, after, on) in [
            (
                "shell cd /work && ls  -la\nls b",
                "Running",
                "Ran",
                "ls -la ls b",
            ),
            ("shell npm test", "Running the tests", "Ran the tests", ""),
            (
                "box__look {\"a\":1}",
                "Asking",
                "Asked",
                "box: look {\"a\":1}",
            ),
            ("read /work/a/b.rs", "Reading", "Read", "a/b.rs"),
            ("write /tmp/b", "Writing", "Wrote", "/tmp/b"),
            ("grep fn main", "Looking for", "Looked for", "fn main"),
            ("think", "Thinking", "Thought", ""),
        ] {
            let doing = Doing::of(step);
            assert_eq!((doing.during, doing.after), (during, after), "{step}");
            assert_eq!(doing.on, on);
        }
    }
}
