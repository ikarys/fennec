//! What changed between two versions: of a folder, of a file, of a text one reads.

use serde::{Deserialize, Serialize};
use similar::{ChangeTag, TextDiff};

/// A file that differs between the user's folder and the agent's copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// Path in the folder, with `/`.
    pub path: String,
    /// What happened to it.
    pub kind: ChangeKind,
    /// Lines written, when it is a text.
    #[serde(default)]
    pub added: usize,
    /// Lines taken away, when it is a text.
    #[serde(default)]
    pub removed: usize,
    /// Tells two contents of the same file apart.
    #[serde(default)]
    pub stamp: u64,
}

/// What happened to a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    /// It is new.
    Added,
    /// Its content is another.
    Modified,
    /// It is gone.
    Deleted,
}

impl ChangeKind {
    /// What happened, in a word, for who reads the list.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Modified => "modified",
            Self::Deleted => "deleted",
        }
    }
}

impl Change {
    /// A change whose lines are not counted.
    pub fn new(path: impl Into<String>, kind: ChangeKind) -> Self {
        Self {
            path: path.into(),
            kind,
            added: 0,
            removed: 0,
            stamp: 0,
        }
    }
}

/// The changes of one text file, as `git diff` shows them; "" when there is none.
pub fn unified(path: &str, old: &str, new: &str) -> String {
    TextDiff::from_lines(old, new)
        .unified_diff()
        .header(&format!("base/{path}"), &format!("work/{path}"))
        .to_string()
}

/// Longest text compared, in bytes: beyond, it takes too long for what it tells.
const COMPARED: usize = 500_000;

/// What became of a text: lines written, lines taken away, and the changes themselves.
pub fn compare(path: &str, old: &str, new: &str) -> (usize, usize, String) {
    if old.len().max(new.len()) > COMPARED {
        return (0, 0, "Too long to be compared here.".to_owned());
    }
    let (added, removed) = count(old, new);
    (added, removed, unified(path, old, new))
}

/// How many lines were written and taken away.
pub fn count(old: &str, new: &str) -> (usize, usize) {
    TextDiff::from_lines(old, new)
        .iter_all_changes()
        .fold((0, 0), |(added, removed), change| match change.tag() {
            ChangeTag::Insert => (added + 1, removed),
            ChangeTag::Delete => (added, removed + 1),
            ChangeTag::Equal => (added, removed),
        })
}

/// A part of a text, and whether it moved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Passage {
    /// What happened to it.
    pub mark: Mark,
    /// Its Markdown.
    pub text: String,
}

/// What happened to a passage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    /// As it was.
    Same,
    /// Written since.
    New,
    /// Taken away since.
    Gone,
}

/// A Markdown text cut into passages that show what changed since `old`. Without it, one passage.
///
/// A passage is always whole: a paragraph, a table, a code block or a list item, never half of one.
pub fn passages(old: Option<&str>, new: &str) -> Vec<Passage> {
    let Some(old) = old else {
        return vec![Passage {
            mark: Mark::Same,
            text: new.to_owned(),
        }];
    };
    let (before, after) = (blocks(old), blocks(new));
    let (left, right): (Vec<&str>, Vec<&str>) = (
        before.iter().map(|text| text.trim_end()).collect(),
        after.iter().map(|text| text.trim_end()).collect(),
    );
    let mut found: Vec<Passage> = Vec::new();
    for change in TextDiff::from_slices(&left, &right).iter_all_changes() {
        let (mark, block) = match change.tag() {
            ChangeTag::Equal => (Mark::Same, change.new_index().and_then(|at| after.get(at))),
            ChangeTag::Insert => (Mark::New, change.new_index().and_then(|at| after.get(at))),
            ChangeTag::Delete => (Mark::Gone, change.old_index().and_then(|at| before.get(at))),
        };
        let block = block.map(String::as_str).unwrap_or_default();
        match found.last_mut().filter(|last| last.mark == mark) {
            Some(last) => last.text.push_str(block),
            None => found.push(Passage {
                mark,
                text: block.to_owned(),
            }),
        }
    }
    found
}

/// Cuts a Markdown text into blocks that can be read alone; joined, they give the text back.
fn blocks(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let (mut fenced, mut ended) = (false, true);
    for line in text.split_inclusive('\n') {
        let bare = line.trim();
        let starts =
            !fenced && !bare.is_empty() && (ended || is_item(bare) || bare.starts_with('#'));
        if bare.starts_with("```") {
            fenced = !fenced;
        }
        ended = !fenced && (bare.is_empty() || bare.starts_with('#'));
        match found.last_mut().filter(|_| !starts) {
            Some(block) => block.push_str(line),
            None => found.push(line.to_owned()),
        }
    }
    found
}

/// Whether a line starts a list item.
fn is_item(line: &str) -> bool {
    let number = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let numbered =
        number.len() < line.len() && (number.starts_with(". ") || number.starts_with(") "));
    numbered || ["- ", "* ", "+ "].iter().any(|mark| line.starts_with(mark))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(old: &str, new: &str) -> Vec<(Mark, String)> {
        passages(Some(old), new)
            .into_iter()
            .map(|p| (p.mark, p.text))
            .collect()
    }

    #[test]
    fn a_diff_reads_like_the_one_of_git() {
        assert_eq!(
            unified("a.txt", "old\n", "new\n"),
            "--- base/a.txt\n+++ work/a.txt\n@@ -1 +1 @@\n-old\n+new\n"
        );
        assert_eq!(unified("a.txt", "same\n", "same\n"), "");
    }

    #[test]
    fn a_missing_final_newline_keeps_lines_apart_and_shows() {
        let none = "\\ No newline at end of file\n";
        assert!(unified("a", "old", "new").ends_with(&format!("-old\n{none}+new\n{none}")));
        assert!(unified("a", "old", "new\n").ends_with(&format!("-old\n{none}+new\n")));
        assert!(unified("a", "old\n", "old").ends_with(&format!("-old\n+old\n{none}")));
    }

    #[test]
    fn separators_inside_a_line_do_not_cut_it() {
        for sep in ["\u{c}", "\u{2028}"] {
            let diff = unified("a", &format!("a{sep}b\n"), &format!("a{sep}c\n"));
            assert!(diff.ends_with(&format!("-a{sep}b\n+a{sep}c\n")), "{diff:?}");
        }
    }

    #[test]
    fn lines_are_counted() {
        assert_eq!(count("a\nb\n", "a\nc\nd\n"), (2, 1));
        assert_eq!(count("", "a\n"), (1, 0));
    }

    #[test]
    fn a_text_is_compared_unless_it_is_huge() {
        let (added, removed, diff) = compare("a", "1\n", "2\n3\n");
        assert!((added, removed) == (2, 1) && diff.contains("+3"));
        assert_eq!(compare("a", "", &"x\n".repeat(COMPARED)).0, 0);
    }

    #[test]
    fn a_new_text_has_no_marks() {
        assert_eq!(
            passages(None, "# A\n\nb"),
            [Passage {
                mark: Mark::Same,
                text: "# A\n\nb".into()
            }]
        );
        assert!(
            marks("a\n", "a\n")
                .iter()
                .all(|(mark, _)| *mark == Mark::Same)
        );
    }

    #[test]
    fn only_the_changed_paragraph_is_marked() {
        let found = marks("# T\n\none\ntwo\n\nend\n", "# T\n\none\n2\n\nend\n");
        let expected = [
            (Mark::Same, "# T\n\n"),
            (Mark::Gone, "one\ntwo\n\n"),
            (Mark::New, "one\n2\n\n"),
            (Mark::Same, "end\n"),
        ];
        assert_eq!(found, expected.map(|(mark, text)| (mark, text.to_owned())));
    }

    #[test]
    fn list_items_change_one_by_one() {
        let found = marks("- a\n- b\n- c\n", "- a\n- B\n- c\n");
        let expected = [
            (Mark::Same, "- a\n"),
            (Mark::Gone, "- b\n"),
            (Mark::New, "- B\n"),
            (Mark::Same, "- c\n"),
        ];
        assert_eq!(found, expected.map(|(mark, text)| (mark, text.to_owned())));
    }

    #[test]
    fn a_code_block_or_a_table_is_never_cut() {
        for whole in [
            "```\na\n\n- b\n# c\n```\n",
            "| a | b |\n|---|---|\n| 1 | 2 |\n",
            "1. one\n   more\n",
        ] {
            assert_eq!(blocks(whole), [whole]);
        }
        let text = "# A\ntext\n\n\n2) x\n- y\n";
        assert_eq!(blocks(text), ["# A\n", "text\n\n\n", "2) x\n", "- y\n"]);
        assert_eq!(blocks(text).concat(), text);
    }
}
