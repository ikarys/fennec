//! Changes a part of a file.

use std::ops::Range;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::tools::args::Args;
use crate::tools::{Output, Tool, files};

/// The tool.
pub struct Edit {
    /// The folder of the work.
    pub work: PathBuf,
}

impl Tool for Edit {
    fn name(&self) -> &'static str {
        "edit"
    }

    fn about(&self) -> &'static str {
        "Replaces a text of a file by another. `old` is copied exactly from the file, without the line numbers, with \
         enough lines around to be the only one."
    }

    fn takes(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "From /work or absolute" },
                "old": { "type": "string", "description": "The text to replace" },
                "new": { "type": "string", "description": "What to put instead" },
                "all": { "type": "boolean", "description": "Replace it everywhere in the file" },
            },
            "required": ["path", "old", "new"],
        })
    }

    fn run(&self, args: &Args) -> Result<Output, String> {
        let path = files::locate(&self.work, args.text("path")?);
        let (old, new) = (args.text("old")?, args.text("new")?);
        let text = files::text(&path)?;
        // The model never sees the ends of lines of Windows, nor writes them. A file that mixes both is left as it is.
        let windows = text.matches("\r\n").count();
        let is_windows = windows > 0 && windows == text.matches('\n').count();
        let before = text;
        let text = if is_windows {
            before.replace("\r\n", "\n")
        } else {
            before.clone()
        };
        let (old, new) = (old.replace("\r\n", "\n"), new.replace("\r\n", "\n"));
        let (mut edited, places) = replace(&text, &old, &new, args.is_set("all"))?;
        if is_windows {
            edited = edited.replace('\n', "\r\n");
        }
        let place = match places.as_slice() {
            [line] => format!("at line {line}"),
            lines => format!("in {} places", lines.len()),
        };
        let said = format!("Edited {} {place}.", path.display());
        files::change(&self.work, &path, &before, &edited, said)
    }
}

/// Replaces `old` by `new`. Gives the text, and the lines where it was found.
fn replace(text: &str, old: &str, new: &str, all: bool) -> Result<(String, Vec<usize>), String> {
    if old.is_empty() {
        return Err("`old` is empty. To create a file or replace it whole, use write.".into());
    }
    if old == new {
        return Err("`old` and `new` are the same: nothing to change.".into());
    }
    let line = |at: usize| text[..at].matches('\n').count() + 1;
    let found: Vec<usize> = text.match_indices(old).map(|(at, _)| at).collect();
    match found.as_slice() {
        [] => {
            let (place, new) = loose(text, old, new).ok_or_else(|| missing(text, old))?;
            let edited = [&text[..place.start], &new, &text[place.end..]].concat();
            Ok((edited, vec![line(place.start)]))
        }
        [at] => Ok((text.replacen(old, new, 1), vec![line(*at)])),
        many if all => Ok((
            text.replace(old, new),
            many.iter().map(|at| line(*at)).collect(),
        )),
        many => {
            let lines: Vec<String> = many.iter().map(|at| line(*at).to_string()).collect();
            Err(format!(
                "`old` is there {} times (lines {}). Add lines around it to tell which one, or set `all`.",
                many.len(),
                lines.join(", ")
            ))
        }
    }
}

/// Finds whole lines that differ only by the spaces around them, when only one place fits. Gives it, with `new`
/// moved to the indentation that is really there.
fn loose(text: &str, old: &str, new: &str) -> Option<(Range<usize>, String)> {
    let wanted: Vec<&str> = old.trim_matches('\n').lines().map(str::trim).collect();
    if wanted.iter().all(|line| line.is_empty()) {
        return None;
    }
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut places = lines
        .windows(wanted.len())
        .enumerate()
        .filter(|(_, lines)| {
            lines
                .iter()
                .map(|line| line.trim())
                .eq(wanted.iter().copied())
        });
    let ((at, place), None) = (places.next()?, places.next()) else {
        return None;
    };
    let start: usize = lines[..at].iter().map(|line| line.len()).sum();
    let place = place.concat();
    let new = without_edges(old, new);
    if new.is_empty() {
        // The lines go, their line break too.
        return Some((start..start + place.len(), String::new()));
    }
    let first = old.trim_matches('\n').lines().next()?;
    let moved = reindent(new, indent(first), indent(&place));
    let end = start + place.strip_suffix('\n').unwrap_or(&place).len();
    Some((start..end, moved))
}

/// `new` without the empty lines that `old` has around it too: they are not part of the change.
fn without_edges<'a>(old: &str, new: &'a str) -> &'a str {
    let before = old.len() - old.trim_start_matches('\n').len();
    let after = old.len() - old.trim_end_matches('\n').len();
    let new = (0..before).fold(new, |new, _| new.strip_prefix('\n').unwrap_or(new));
    (0..after).fold(new, |new, _| new.strip_suffix('\n').unwrap_or(new))
}

/// Moves a text from an indentation to another.
fn reindent(text: &str, from: &str, to: &str) -> String {
    let moved: Vec<String> = text
        .split('\n')
        .map(|line| match line.strip_prefix(from) {
            Some(rest) if !line.trim().is_empty() => format!("{to}{rest}"),
            _ => line.into(),
        })
        .collect();
    moved.join("\n")
}

/// The spaces a line starts with.
fn indent(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

/// Says that a text is not there, and where to look.
fn missing(text: &str, old: &str) -> String {
    let first = old.lines().map(str::trim).find(|line| !line.is_empty());
    let first = first.unwrap_or_default();
    let near: Vec<String> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !first.is_empty() && line.contains(first))
        .map(|(at, _)| (at + 1).to_string())
        .take(5)
        .collect();
    if near.is_empty() {
        "`old` is not in the file, not even its first line. Read the file again: it may have changed.".into()
    } else {
        format!(
            "`old` is not in the file as it is written. Its first line is at line {}: read there, then copy the text \
             exactly.",
            near.join(", ")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::run;

    fn edited(text: &str, old: &str, new: &str) -> Result<String, String> {
        replace(text, old, new, false).map(|(text, _)| text)
    }

    #[test]
    fn the_only_place_is_replaced() {
        assert_eq!(
            replace("a\nb\nc", "b", "x", false),
            Ok(("a\nx\nc".into(), vec![2]))
        );
        assert_eq!(edited("a $1 b", "$1", "$2"), Ok("a $2 b".into()));
    }

    #[test]
    fn several_places_need_a_choice() {
        let error = edited("a\nb\na", "a", "x").unwrap_err();
        assert!(error.contains("2 times (lines 1, 3)"));
        assert_eq!(
            replace("a\nb\na", "a", "x", true),
            Ok(("x\nb\nx".into(), vec![1, 3]))
        );
    }

    #[test]
    fn spaces_that_differ_do_not_matter_when_one_place_fits() {
        let text = "fn a() {\n        one();\n        two();\n}\n";
        assert_eq!(
            edited(text, "  one();\n  two();", "  one();\n    three();"),
            Ok("fn a() {\n        one();\n          three();\n}\n".into())
        );
        assert_eq!(edited("a  \nb\n", "a\nb", "c"), Ok("c\n".into()));
        assert!(
            edited(" a;\n b;\n  a;\n  b;\n", "a;\nb;", "c;").is_err(),
            "two places fit"
        );
        assert!(edited("\n \n", "  \n  ", "c").is_err(), "only spaces");
    }

    #[test]
    fn a_loose_place_loses_and_gains_only_what_is_asked() {
        let text = "a:\n    one\n    two\nb\n";
        assert_eq!(edited(text, "one\n  two\n", ""), Ok("a:\nb\n".into()));
        assert_eq!(edited(text, "one\n  two", ""), Ok("a:\nb\n".into()));
        assert_eq!(
            edited(text, "one\n  two\n", "one\n\n"),
            Ok("a:\n    one\n\nb\n".into())
        );
    }

    #[test]
    fn what_is_not_there_is_explained() {
        let near = edited("let a = 1;\nlet b = 2;\n", "let a = 1;\nlet c", "x").unwrap_err();
        assert!(near.contains("at line 1"));
        assert!(
            edited("a", "zzz", "x")
                .unwrap_err()
                .contains("not even its first line")
        );
        assert!(edited("a", "", "x").is_err() && edited("a", "a", "a").is_err());
    }

    #[test]
    fn the_ends_of_lines_are_kept() {
        let work = tempfile::tempdir().unwrap();
        let path = work.path().join("a");
        std::fs::write(&path, "one\r\ntwo\r\n").unwrap();
        let tool = Edit {
            work: work.path().into(),
        };
        let said = run(
            &tool,
            json!({ "path": "a", "old": "one\ntwo", "new": "1\n2" }),
        )
        .unwrap();
        assert!(said.ends_with("at line 1."));
        assert_eq!(std::fs::read(&path).unwrap(), b"1\r\n2\r\n");
        std::fs::write(&path, "one\r\ntwo\nthree\n").unwrap();
        run(&tool, json!({ "path": "a", "old": "three", "new": "3" })).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"one\r\ntwo\n3\n");
    }
}
