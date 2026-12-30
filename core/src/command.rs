//! A command is a reusable prompt the user keeps in a Markdown file.
//! It is called by typing `/name` and what follows.

use serde::{Deserialize, Serialize};

/// Where a command is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Kept in the folder of the project.
    Project,
    /// Kept for all the projects of the user.
    User,
}

/// The front matter line that opens and closes a command file.
const FRONT_MATTER: &str = "---";

/// The placeholder that what follows the name takes the place of.
const PLACEHOLDER: &str = "$ARGUMENTS";

/// A reusable prompt the user keeps in a Markdown file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Command {
    /// The name typed after `/` to call it.
    pub name: String,
    /// What it does, for a list.
    pub what: String,
    /// What to write after its name, `""` when it does not say.
    pub hint: String,
    /// Where its file is kept.
    pub scope: Scope,
    /// Where its file is, made to be shown.
    pub path: String,
    /// The prompt.
    pub text: String,
}

impl Command {
    /// Reads a command from its file.
    /// Returns `None` when the name is not valid or the prompt is blank.
    pub fn read(name: &str, file: &str, scope: Scope, path: String) -> Option<Self> {
        if !is_name(name) {
            return None;
        }
        let lines: Vec<&str> = file.trim_start_matches('\u{feff}').lines().collect();
        let (matter, prompt) = parts(&lines);
        let text = prompt.join("\n").trim().to_owned();
        if text.is_empty() {
            return None;
        }
        let (mut what, mut hint) = (String::new(), String::new());
        for (key, value) in matter.iter().filter_map(|line| line.split_once(':')) {
            // A key that starts with a blank belongs to the one above.
            match key.trim_end() {
                "description" => what = parse_value(value),
                "argument-hint" => hint = parse_value(value),
                _ => {}
            }
        }
        if what.is_empty() {
            what = first_line(&text);
        }
        Some(Self {
            name: name.to_owned(),
            what,
            hint,
            scope,
            path,
            text,
        })
    }

    /// What to write in a new file for this `what` and `text`.
    /// Reading it back gives the same `what` and `text` again.
    pub fn file(what: &str, text: &str) -> String {
        let trimmed = text.trim();
        if what.trim().is_empty() {
            return format!("{trimmed}\n");
        }
        let collapsed = what.split_whitespace().collect::<Vec<_>>().join(" ");
        let json = serde_json::Value::from(collapsed);
        format!("{FRONT_MATTER}\ndescription: {json}\n{FRONT_MATTER}\n\n{trimmed}\n")
    }

    /// Fills the prompt of this command from a typed message.
    /// The message is like `/fix the total`.
    pub fn fill(&self, typed: &str) -> Words {
        let text = typed.trim().to_owned();
        let Some(following) = after_name(&self.name, &text) else {
            return Words::from(typed);
        };
        let mut prompt = Vec::new();
        let mut add = |text: &str, typed| {
            if !text.is_empty() {
                let text = text.to_owned();
                prompt.push(Piece { text, typed });
            }
        };
        for (index, part) in self.text.split(PLACEHOLDER).enumerate() {
            if index > 0 {
                add(following, true);
            }
            add(part, false);
        }
        // A file that does not say where: at the end, so that nothing typed is lost.
        if !following.is_empty() && !self.text.contains(PLACEHOLDER) {
            add("\n\n", false);
            add(following, true);
        }
        Words { text, prompt }
    }
}

/// A part of a prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    /// The text of this part.
    pub text: String,
    /// These are the words of the user, not the ones of the file.
    pub typed: bool,
}

/// What the user said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words {
    /// As they typed it, trimmed only by `fill`.
    pub text: String,
    /// What the model gets in its place, empty when it gets the same.
    pub prompt: Vec<Piece>,
}

impl From<&str> for Words {
    /// Builds words with no prompt in place of the text.
    fn from(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            prompt: Vec::new(),
        }
    }
}

impl Words {
    /// What the model gets for these words.
    pub fn received(&self) -> String {
        received(&self.text, &self.prompt)
    }
}

/// What the model gets for `text` and `prompt`.
/// The pieces put together, or `text` when there are none.
pub fn received(text: &str, prompt: &[Piece]) -> String {
    if prompt.is_empty() {
        return text.to_owned();
    }
    prompt.iter().map(|piece| piece.text.as_str()).collect()
}

/// The name in a message that starts with `/`, blanks before it ignored.
/// What goes from there to the next blank or the end.
/// `None` without `/` first or when it is empty.
pub fn called(typed: &str) -> Option<&str> {
    let rest = typed.trim_start().strip_prefix('/')?;
    let name = rest.split(char::is_whitespace).next()?;
    (!name.is_empty()).then_some(name)
}

/// Whether `name` can call a command.
/// Not empty, only ASCII letters, digits, `-` and `_`, starting with a letter or a digit.
pub fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The lines of the front matter, none without one, and those of the prompt.
fn parts<'a, 'b>(lines: &'a [&'b str]) -> (&'a [&'b str], &'a [&'b str]) {
    if let Some((first, rest)) = lines.split_first()
        && is_delimiter(first)
        && let Some(end) = rest.iter().position(|line| is_delimiter(line))
    {
        return (&rest[..end], &rest[end + 1..]);
    }
    (&[], lines)
}

/// Whether a line is a front matter delimiter, trailing blanks ignored.
fn is_delimiter(line: &str) -> bool {
    line.trim_end() == FRONT_MATTER
}

/// Reads a front matter value that may be quoted or a block indicator.
fn parse_value(raw: &str) -> String {
    let value = raw.trim();
    match value {
        "|" | ">" | "|-" | ">-" => String::new(),
        _ if value.len() > 1 && value.starts_with('"') && value.ends_with('"') => {
            serde_json::from_str(value).unwrap_or_else(|_| value.to_owned())
        }
        _ => {
            if let Some(inner) = value
                .strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
            {
                return inner.replace("''", "'");
            }
            value.to_owned()
        }
    }
}

/// The first non-blank line without its leading `#` and blanks.
fn first_line(prompt: &str) -> String {
    let mut lines = prompt
        .lines()
        .map(|line| line.trim().trim_start_matches('#').trim());
    let first = lines.find(|line| !line.is_empty());
    first.unwrap_or_default().to_owned()
}

/// What follows the name in a message that calls it, trimmed.
/// `None` when the message does not call this name.
fn after_name<'a>(name: &str, typed: &'a str) -> Option<&'a str> {
    let rest = typed.trim_start().strip_prefix('/')?;
    let after = rest.strip_prefix(name)?;
    (after.is_empty() || after.starts_with(char::is_whitespace)).then(|| after.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a command with the given text.
    fn command(text: &str) -> Command {
        Command {
            name: "fix".into(),
            what: "Fix a bug".into(),
            hint: String::new(),
            scope: Scope::Project,
            path: "fix.md".into(),
            text: text.into(),
        }
    }

    #[test]
    fn a_scope_is_written_in_snake_case() {
        assert_eq!(
            serde_json::to_string(&Scope::Project).unwrap(),
            "\"project\""
        );
        assert_eq!(serde_json::to_string(&Scope::User).unwrap(), "\"user\"");
        let scope: Scope = serde_json::from_str("\"user\"").unwrap();
        assert_eq!(scope, Scope::User);
    }

    #[test]
    fn a_name_with_a_dash_or_digit_is_valid() {
        assert!(is_name("fix"));
        assert!(is_name("fix-bug_2"));
        assert!(is_name("9lives"));
        assert!(!is_name(""));
        assert!(!is_name("-fix"));
        assert!(!is_name("_fix"));
        assert!(!is_name("fix bug"));
        assert!(!is_name("fix/bug"));
        assert!(!is_name("fixé"));
    }

    #[test]
    fn a_name_is_taken_to_the_next_blank() {
        assert_eq!(called("  /fix the total"), Some("fix"));
        assert_eq!(called("/fix"), Some("fix"));
        assert_eq!(called("/etc/hosts x"), Some("etc/hosts"));
        assert_eq!(called("fix x"), None);
        assert_eq!(called("/"), None);
        assert_eq!(called("/ fix"), None);
        assert_eq!(called(""), None);
    }

    #[test]
    fn a_file_without_a_description_uses_its_first_line() {
        let read = Command::read(
            "fix",
            "  \n# Fix a bug.\n\nDo it now.  \n",
            Scope::Project,
            "fix.md".into(),
        )
        .unwrap();
        assert_eq!(read.what, "Fix a bug.");
        assert_eq!(read.hint, "");
        assert_eq!(read.text, "# Fix a bug.\n\nDo it now.");
        assert_eq!(read.name, "fix");
        assert_eq!(read.scope, Scope::Project);
        assert_eq!(read.path, "fix.md");
    }

    #[test]
    fn a_file_without_a_description_uses_a_plain_first_line() {
        let read = Command::read("fix", "Just do it.\nBody", Scope::User, "p".into()).unwrap();
        assert_eq!(read.what, "Just do it.");
    }

    #[test]
    fn front_matter_gives_what_and_hint() {
        let file = "---\ndescription: Fix a bug at its root cause.\nargument-hint: name=<slug> symptom=<text>\nfields:\n  - {name: name}\n---\n\nDo it.\n";
        let read = Command::read("fix", file, Scope::User, "fix.md".into()).unwrap();
        assert_eq!(read.what, "Fix a bug at its root cause.");
        assert_eq!(read.hint, "name=<slug> symptom=<text>");
        assert_eq!(read.text, "Do it.");
    }

    #[test]
    fn an_indented_line_is_not_a_front_matter_key() {
        let file = "---\n  description: Nested\n---\n# Real title\nBody";
        let read = Command::read("fix", file, Scope::Project, "p".into()).unwrap();
        assert_eq!(read.what, "Real title");
    }

    #[test]
    fn a_file_without_a_closing_delimiter_is_the_prompt() {
        let read = Command::read(
            "fix",
            "---\ndescription: Not front matter\nBody",
            Scope::Project,
            "p".into(),
        )
        .unwrap();
        assert_eq!(read.text, "---\ndescription: Not front matter\nBody");
        assert_eq!(read.what, "---");
    }

    #[test]
    fn a_closing_delimiter_may_have_trailing_blanks() {
        let read = Command::read(
            "fix",
            "---\ndescription: Fix it\n---  \nDo it",
            Scope::Project,
            "p".into(),
        )
        .unwrap();
        assert_eq!(read.what, "Fix it");
        assert_eq!(read.text, "Do it");
    }

    #[test]
    fn a_file_may_start_with_a_bom_and_use_crlf() {
        let read = Command::read(
            "fix",
            "\u{feff}---\r\ndescription: Fix it\r\n---\r\n\r\nDo it.\r\n",
            Scope::Project,
            "p".into(),
        )
        .unwrap();
        assert_eq!(read.what, "Fix it");
        assert_eq!(read.text, "Do it.");
    }

    #[test]
    fn a_double_quoted_value_is_read_as_json() {
        let read = Command::read(
            "fix",
            "---\ndescription: \"Fix \\\"the\\\" bug\"\n---\nDo it",
            Scope::Project,
            "p".into(),
        )
        .unwrap();
        assert_eq!(read.what, "Fix \"the\" bug");
    }

    #[test]
    fn a_double_quoted_value_that_is_not_json_keeps_its_quotes() {
        let read = Command::read(
            "fix",
            "---\ndescription: \"bad \\q\"\n---\nDo it",
            Scope::Project,
            "p".into(),
        )
        .unwrap();
        assert_eq!(read.what, "\"bad \\q\"");
    }

    #[test]
    fn a_single_quoted_value_loses_its_quotes() {
        let read = Command::read(
            "fix",
            "---\ndescription: 'It''s fine'\n---\nDo it",
            Scope::Project,
            "p".into(),
        )
        .unwrap();
        assert_eq!(read.what, "It's fine");
    }

    #[test]
    fn a_block_indicator_value_counts_as_empty() {
        let read = Command::read(
            "fix",
            "---\ndescription: |\nargument-hint: >-\n---\n# Do the thing\nBody",
            Scope::Project,
            "p".into(),
        )
        .unwrap();
        assert_eq!(read.what, "Do the thing");
        assert_eq!(read.hint, "");
    }

    #[test]
    fn a_read_with_a_bad_name_or_blank_prompt_is_none() {
        assert_eq!(
            Command::read("fix bug", "Do it", Scope::Project, "p".into()),
            None
        );
        assert_eq!(
            Command::read("fix", "   \n", Scope::Project, "p".into()),
            None
        );
        assert_eq!(
            Command::read(
                "fix",
                "---\ndescription: Fix\n---\n  ",
                Scope::Project,
                "p".into()
            ),
            None
        );
    }

    #[test]
    fn file_writes_front_matter_then_a_blank_line() {
        assert_eq!(
            Command::file("Fix a bug", "  Do it.  "),
            "---\ndescription: \"Fix a bug\"\n---\n\nDo it.\n"
        );
    }

    #[test]
    fn file_without_what_has_no_front_matter() {
        assert_eq!(Command::file("", "  Do it. "), "Do it.\n");
        assert_eq!(Command::file("   ", "Do it."), "Do it.\n");
    }

    #[test]
    fn file_round_trips_with_quotes_and_accents() {
        let made = Command::file("Fix \"café\" bug", "  Fix it, café.  ");
        let read = Command::read("fix", &made, Scope::Project, "p".into()).unwrap();
        assert_eq!(read.what, "Fix \"café\" bug");
        assert_eq!(read.text, "Fix it, café.");
    }

    #[test]
    fn file_collapses_blanks_in_what_before_round_trip() {
        let made = Command::file("Fix  a\n\tbug  now", "Do it.");
        let read = Command::read("fix", &made, Scope::Project, "p".into()).unwrap();
        assert_eq!(read.what, "Fix a bug now");
    }

    #[test]
    fn fill_replaces_every_placeholder() {
        let words = command("Fix $ARGUMENTS now.").fill("/fix the total");
        assert_eq!(words.text, "/fix the total");
        assert_eq!(
            words.prompt,
            vec![
                Piece {
                    text: "Fix ".into(),
                    typed: false
                },
                Piece {
                    text: "the total".into(),
                    typed: true
                },
                Piece {
                    text: " now.".into(),
                    typed: false
                },
            ]
        );
        assert_eq!(words.received(), "Fix the total now.");
    }

    #[test]
    fn fill_does_not_replace_inside_what_follows() {
        let words = command("Do $ARGUMENTS").fill("/fix use $ARGUMENTS now");
        assert_eq!(
            words.prompt,
            vec![
                Piece {
                    text: "Do ".into(),
                    typed: false
                },
                Piece {
                    text: "use $ARGUMENTS now".into(),
                    typed: true
                },
            ]
        );
        assert_eq!(words.received(), "Do use $ARGUMENTS now");
    }

    #[test]
    fn fill_with_two_placeholders_keeps_the_middle() {
        let words = command("$ARGUMENTS and $ARGUMENTS").fill("/fix x");
        assert_eq!(words.received(), "x and x");
    }

    #[test]
    fn fill_without_placeholder_appends_after_an_empty_line() {
        let words = command("Do it.").fill("/fix extra");
        assert_eq!(
            words.prompt,
            vec![
                Piece {
                    text: "Do it.".into(),
                    typed: false
                },
                Piece {
                    text: "\n\n".into(),
                    typed: false
                },
                Piece {
                    text: "extra".into(),
                    typed: true
                },
            ]
        );
        assert_eq!(words.received(), "Do it.\n\nextra");
    }

    #[test]
    fn fill_with_nothing_after_the_name_uses_the_text() {
        let words = command("Do it.").fill("  /fix  ");
        assert_eq!(words.text, "/fix");
        assert_eq!(
            words.prompt,
            vec![Piece {
                text: "Do it.".into(),
                typed: false
            }]
        );
        assert_eq!(words.received(), "Do it.");
    }

    #[test]
    fn fill_with_nothing_after_the_name_drops_the_placeholder() {
        let words = command("Do $ARGUMENTS now.").fill("/fix");
        assert_eq!(
            words.prompt,
            vec![
                Piece {
                    text: "Do ".into(),
                    typed: false
                },
                Piece {
                    text: " now.".into(),
                    typed: false
                },
            ]
        );
        assert!(words.prompt.iter().all(|piece| !piece.text.is_empty()));
    }

    #[test]
    fn fill_for_another_name_stays_plain_words() {
        let words = command("Do $ARGUMENTS").fill("/other x");
        assert!(words.prompt.is_empty());
        assert_eq!(words.received(), "/other x");
    }

    #[test]
    fn words_from_text_keeps_it_as_typed() {
        let words = Words::from("  hi there  ");
        assert_eq!(words.text, "  hi there  ");
        assert!(words.prompt.is_empty());
        assert_eq!(words.received(), "  hi there  ");
    }

    #[test]
    fn received_joins_pieces_or_falls_back_to_the_text() {
        assert_eq!(received("hi", &[]), "hi");
        assert_eq!(
            received(
                "hi",
                &[
                    Piece {
                        text: "a".into(),
                        typed: false
                    },
                    Piece {
                        text: "b".into(),
                        typed: true
                    },
                ]
            ),
            "ab"
        );
    }

    #[test]
    fn a_piece_round_trips_through_json() {
        let piece = Piece {
            text: "café".into(),
            typed: true,
        };
        let back: Piece = serde_json::from_str(&serde_json::to_string(&piece).unwrap()).unwrap();
        assert_eq!(back, piece);
    }
}
