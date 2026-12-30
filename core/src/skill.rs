//! A skill is a folder of instructions the agent reads itself when a task matches.
//! It is told of by its name and its description only.

use serde::Serialize;

use crate::command::{self, Piece, Scope, Words};
use crate::text;

/// Where the skills are, for the agent.
pub const ROOT: &str = "/opt/skills";

/// The file that makes a folder a skill.
const FILE: &str = "SKILL.md";

/// Longest description told to the agent, in characters.
const WIDTH: usize = 300;

/// The front matter line that opens and closes a skill file.
const FRONT_MATTER: &str = "---";

/// A skill the agent may read: a folder of instructions told of by one line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skill {
    /// The name of its folder, the one typed after `/`.
    pub name: String,
    /// What it does, one line, for the list told to the agent.
    pub what: String,
    /// Where it is kept.
    pub scope: Scope,
    /// Where its file is, made to be shown.
    pub path: String,
}

impl Skill {
    /// Reads a skill from the text of its `SKILL.md`.
    /// `name` is the name of its folder; `file` the text of SKILL.md; `path` where the file is, made to be shown.
    /// Returns `None` when the name is not valid or there is no description to tell.
    pub fn read(name: &str, file: &str, scope: Scope, path: String) -> Option<Self> {
        if !command::is_name(name) {
            return None;
        }
        let lines: Vec<&str> = file.trim_start_matches('\u{feff}').lines().collect();
        let what = description(&lines)?;
        let what = text::shorten(&collapse(&what), WIDTH);
        if what.is_empty() {
            return None;
        }
        Some(Self {
            name: name.to_owned(),
            what,
            scope,
            path,
        })
    }

    /// Where the agent reads it: "/opt/skills/NAME/SKILL.md".
    pub fn file(&self) -> String {
        format!("{ROOT}/{}/{}", self.name, FILE)
    }

    /// What the model gets when the user calls it with `/NAME what follows`.
    pub fn fill(&self, typed: &str) -> Words {
        let text = typed.trim().to_owned();
        let following = after_name(&self.name, &text);
        let head = if following.is_empty() {
            format!(
                "Use your skill `{}`: read {} first, whole, then follow it.",
                self.name,
                self.file()
            )
        } else {
            format!(
                "Use your skill `{}`: read {} first, whole, then follow it for this:\n\n",
                self.name,
                self.file()
            )
        };
        let mut prompt = vec![Piece {
            text: head,
            typed: false,
        }];
        if !following.is_empty() {
            prompt.push(Piece {
                text: following.to_owned(),
                typed: true,
            });
        }
        Words { text, prompt }
    }
}

/// What a skill file says, without its front matter.
pub fn body(file: &str) -> String {
    let lines: Vec<&str> = file.trim_start_matches('\u{feff}').lines().collect();
    parts(&lines).1.join("\n").trim().to_owned()
}

/// The skills as the agent is told of them: one line each, "- NAME: WHAT".
pub fn listing(skills: &[Skill]) -> String {
    skills
        .iter()
        .map(|skill| format!("- {}: {}", skill.name, skill.what))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The description of a skill file: the `description` of its front matter, or its first line.
fn description(lines: &[&str]) -> Option<String> {
    let (matter, rest) = parts(lines);
    let found = matter
        .iter()
        .position(|line| {
            line.split_once(':')
                .is_some_and(|(key, _)| key.trim_end() == "description")
        })
        .map(|index| value(matter, index));
    match found {
        Some(what) if !what.trim().is_empty() => Some(what),
        _ => first_line(rest),
    }
}

/// The lines of the front matter, none without one, and those of the text.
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

/// The value of the `description` key at `index`, with the indented lines that go on it.
fn value(matter: &[&str], index: usize) -> String {
    let head = matter[index]
        .split_once(':')
        .map_or("", |(_, value)| value.trim());
    let mut rest = Vec::new();
    for line in &matter[index + 1..] {
        if !line.starts_with([' ', '\t']) {
            break;
        }
        rest.push(line.trim());
    }
    if rest.is_empty() {
        return unquote(head);
    }
    let head = match head {
        "" | "|" | ">" | "|-" | ">-" => "",
        other => other,
    };
    let mut all = vec![head];
    all.extend(rest);
    all.join(" ")
}

/// A quoted value loses its quotes: JSON rules for double, `''` for a single one.
fn unquote(value: &str) -> String {
    if value.len() > 1 && value.starts_with('"') && value.ends_with('"') {
        return serde_json::from_str(value).unwrap_or_else(|_| value.to_owned());
    }
    if let Some(inner) = value
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
    {
        return inner.replace("''", "'");
    }
    value.to_owned()
}

/// The first non-blank line of the text, without its leading `#` and blanks.
fn first_line(lines: &[&str]) -> Option<String> {
    lines
        .iter()
        .map(|line| line.trim().trim_start_matches('#').trim())
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}

/// All the whitespace runs of `text` become one space, and it is trimmed.
fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What follows the name in a message that calls it, trimmed, `""` when there is none.
fn after_name<'a>(name: &str, typed: &'a str) -> &'a str {
    let rest = typed.trim_start();
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    match rest.strip_prefix(name) {
        Some(after) if after.is_empty() || after.starts_with(char::is_whitespace) => after.trim(),
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A skill of the project, for the tests of `fill` and `listing`.
    fn skill() -> Skill {
        Skill {
            name: "adr".into(),
            what: "Record a decision".into(),
            scope: Scope::Project,
            path: ".claude/skills/adr/SKILL.md".into(),
        }
    }

    #[test]
    fn a_folded_description_is_joined_with_one_space() {
        let file = "---\ndescription: >\n  Record an\n  architecture\n  decision.\nname: adr\n---\n\nDo it.\n";
        let read = Skill::read("adr", file, Scope::Project, "p".into()).unwrap();
        assert_eq!(read.what, "Record an architecture decision.");
        assert_eq!(read.name, "adr");
        assert_eq!(read.scope, Scope::Project);
        assert_eq!(read.path, "p");
    }

    #[test]
    fn a_description_may_go_on_over_indented_lines() {
        let file = "---\ndescription: Record\n  an architecture\n  decision.\n---\nDo it.\n";
        let read = Skill::read("adr", file, Scope::Project, "p".into()).unwrap();
        assert_eq!(read.what, "Record an architecture decision.");
    }

    #[test]
    fn a_quoted_description_loses_its_quotes() {
        let file = "---\ndescription: \"Record \\\"the\\\" decision\"\n---\nDo it.\n";
        let read = Skill::read("adr", file, Scope::Project, "p".into()).unwrap();
        assert_eq!(read.what, "Record \"the\" decision");
        let file = "---\ndescription: 'It''s fine'\n---\nDo it.\n";
        let read = Skill::read("adr", file, Scope::Project, "p".into()).unwrap();
        assert_eq!(read.what, "It's fine");
    }

    #[test]
    fn a_file_without_front_matter_uses_its_first_line() {
        let read = Skill::read(
            "adr",
            "\n# Record a decision\n\nDo it.\n",
            Scope::User,
            "p".into(),
        )
        .unwrap();
        assert_eq!(read.what, "Record a decision");
        assert_eq!(read.scope, Scope::User);
    }

    #[test]
    fn the_body_leaves_the_front_matter_out() {
        assert_eq!(
            body("---\ndescription: x\n---\n\n# Do it\n\nNow.\n"),
            "# Do it\n\nNow."
        );
        assert_eq!(body("# Do it\n"), "# Do it");
    }

    #[test]
    fn a_name_that_is_not_one_is_no_skill() {
        assert_eq!(
            Skill::read("adr bug", "Do it", Scope::Project, "p".into()),
            None
        );
        assert_eq!(Skill::read("", "Do it", Scope::Project, "p".into()), None);
    }

    #[test]
    fn a_skill_without_a_description_is_none() {
        assert_eq!(
            Skill::read("adr", "   \n\n", Scope::Project, "p".into()),
            None
        );
        assert_eq!(
            Skill::read(
                "adr",
                "---\ndescription: \n---\n  \n",
                Scope::Project,
                "p".into()
            ),
            None
        );
    }

    #[test]
    fn a_long_description_is_cut() {
        let long = "a".repeat(WIDTH + 100);
        let file = format!("---\ndescription: {long}\n---\nDo it.\n");
        let read = Skill::read("adr", &file, Scope::Project, "p".into()).unwrap();
        assert!(read.what.chars().count() <= WIDTH + 1);
        assert!(read.what.len() < long.len());
    }

    #[test]
    fn file_is_where_the_agent_reads_it() {
        assert_eq!(skill().file(), "/opt/skills/adr/SKILL.md");
    }

    #[test]
    fn fill_tells_the_agent_what_to_read_and_what_follows() {
        let words = skill().fill("/adr the choice of the database");
        assert_eq!(words.text, "/adr the choice of the database");
        assert_eq!(
            words.prompt,
            vec![
                Piece {
                    text: "Use your skill `adr`: read /opt/skills/adr/SKILL.md first, whole, then follow it for this:\n\n".into(),
                    typed: false,
                },
                Piece {
                    text: "the choice of the database".into(),
                    typed: true,
                },
            ]
        );
        assert_eq!(
            words.received(),
            words.prompt[0].text.to_owned() + "the choice of the database"
        );
    }

    #[test]
    fn fill_without_words_only_tells_what_to_read() {
        let words = skill().fill("  /adr  ");
        assert_eq!(words.text, "/adr");
        assert_eq!(
            words.prompt,
            vec![Piece {
                text: "Use your skill `adr`: read /opt/skills/adr/SKILL.md first, whole, then follow it.".into(),
                typed: false,
            }]
        );
    }

    #[test]
    fn listing_is_one_line_per_skill() {
        let mut other = skill();
        other.name = "fix".into();
        other.what = "Fix a bug".into();
        assert_eq!(
            listing(&[skill(), other]),
            "- adr: Record a decision\n- fix: Fix a bug"
        );
        assert_eq!(listing(&[]), "");
    }
}
