//! Says in plain words what the engine is doing.

use crate::step::{COMPACT, THINK};

/// Programs whose `test` command runs tests.
const RUNNERS: [&str; 5] = ["npm", "cargo", "go", "just", "make"];
/// Endings of the pictures an engine can look at.
const PICTURES: [&str; 4] = [".png", ".jpg", ".jpeg", ".webp"];

/// Turns a step of the engine, a tool then what it is used on, into a short sentence.
pub fn plain(step: &str) -> String {
    let (tool, what) = step.split_once(' ').unwrap_or((step, ""));
    let name = what
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    match tool {
        "shell" | "bash" => plain_command(what).into(),
        "read" if is_picture(what) => "Looking at a picture".into(),
        "read" if ["/work", ".", ""].contains(&what.trim_end_matches('/')) => {
            "Looking around the folder".into()
        }
        "read" => format!("Reading {name}"),
        "write" | "edit" | "patch" if name.is_empty() => "Writing".into(),
        "write" | "edit" | "patch" => format!("Writing {name}"),
        "glob" | "grep" => "Searching the files".into(),
        "draw" => "Making a picture".into(),
        THINK => "Thinking".into(),
        COMPACT => "Summing up the conversation".into(),
        "web_fetch" => "Reading a web page".into(),
        _ if tool.starts_with("web") => "Searching the web".into(),
        _ => step.into(),
    }
}

/// What a shell command is for, from the programs it calls.
fn plain_command(command: &str) -> &'static str {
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
        "Looking at the page"
    } else if runs_tests(&words) {
        "Running the tests"
    } else if calls("curl") {
        "Trying it out"
    } else {
        "Running a command"
    }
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

/// Whether a path ends like a picture.
fn is_picture(path: &str) -> bool {
    let path = path.to_lowercase();
    PICTURES.iter().any(|ending| path.ends_with(ending))
}

#[cfg(test)]
mod tests {
    use super::plain;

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
            ("read /work/a/shot.PNG", "Looking at a picture"),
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
            ("draw a fox", "Making a picture"),
            ("Preparing the frame", "Preparing the frame"),
        ] {
            assert_eq!(plain(step), said, "{step}");
        }
    }
}
