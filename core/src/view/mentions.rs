//! The files that can be named while a word that starts with `@` is being typed.

use std::collections::BTreeSet;

use crate::machine::is_plain;
use crate::view::commands::{Act, Choice, Menu};

/// How many are shown: one more letter does better than a longer list.
const FOUND: usize = 8;

/// The files that match what follows the sign, the best first. Without a word, the ones that `changed`, then the ones at
/// the top of the folder.
///
/// An agent names its files as it likes: one whose name hides a part of itself is left out.
pub fn mentions<'a>(
    asked: &str,
    files: impl Iterator<Item = &'a str>,
    changed: &BTreeSet<&str>,
) -> Menu {
    let wanted = asked.to_lowercase();
    let plain = files.filter(|path| is_plain(path) && !path.contains(['\n', '\t', '`']));
    let mut found: Vec<_> = plain
        .filter_map(|path| {
            let old = !changed.contains(path);
            let depth = path.matches('/').count();
            Some((rank(&wanted, path)?, old, depth, path.len(), path))
        })
        .collect();
    found.sort_unstable();
    let picks = found.into_iter().take(FOUND);
    Menu {
        picks: picks
            .map(|(_, old, _, _, path)| choice(&wanted, path, !old))
            .collect(),
        ..Menu::default()
    }
}

/// How well a file matches, 0 for the best. `None` when it does not.
fn rank(wanted: &str, path: &str) -> Option<u8> {
    let path = path.to_lowercase();
    let name = path.rsplit('/').next().unwrap_or_default();
    match wanted {
        "" => Some(0),
        _ if name == wanted => Some(0),
        _ if name.starts_with(wanted) => Some(1),
        _ if name.contains(wanted) => Some(2),
        _ if path.contains(wanted) => Some(3),
        _ => None,
    }
}

/// The line of a file: its name, then its folder.
fn choice(wanted: &str, path: &str, changed: bool) -> Choice {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    // Only small letters can be a different length: then nothing is marked.
    let low = name.to_lowercase();
    let start = low.find(wanted).filter(|_| low.len() == name.len());
    let parts = start.and_then(|start| {
        let end = start + wanted.len();
        Some((name.get(..start)?, name.get(start..end)?, name.get(end..)?))
    });
    let (before, word, after) = parts.unwrap_or((name, "", ""));
    Choice {
        before: before.into(),
        word: word.into(),
        after: after.into(),
        what: folder.into(),
        from: if changed { "changed" } else { "" },
        act: Act::Write {
            // Its end would not be seen otherwise.
            text: match path.contains(' ') {
                true => format!("`{path}` "),
                false => format!("{path} "),
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is offered for a word, in a folder with these files, the last one changed.
    fn offered(asked: &str) -> Vec<String> {
        let files = [
            "README.md",
            "docs/read/me.md",
            "docs/the plan.md",
            "src/reader.rs",
            "src/a/thread.rs",
            "src/a/late.rs",
        ];
        let changed = BTreeSet::from(["src/a/late.rs", "gone.rs"]);
        let menu = mentions(asked, files.into_iter(), &changed);
        let line = |one: &Choice| {
            let Choice {
                before,
                word,
                after,
                what,
                from,
                ..
            } = one;
            format!("{before}[{word}]{after} {what} {from}")
                .trim_end()
                .to_owned()
        };
        menu.picks.iter().map(line).collect()
    }

    #[test]
    fn the_sign_alone_shows_what_changed_then_the_top() {
        let all = offered("");
        assert_eq!(all[..2], ["[]late.rs src/a changed", "[]README.md"]);
        assert_eq!(all.len(), 6);
    }

    #[test]
    fn the_name_comes_before_the_folder() {
        let found = [
            "[READ]ME.md",
            "[read]er.rs src",
            "th[read].rs src/a",
            "me.md[] docs/read",
        ];
        assert_eq!(offered("Read"), found);
        assert_eq!(offered("src/a/t"), ["thread.rs[] src/a"]);
        assert_eq!(offered("bob"), [""; 0]);
    }

    #[test]
    fn picking_writes_the_path() {
        let write = |path| {
            mentions("", [path].into_iter(), &BTreeSet::new()).picks[0]
                .act
                .clone()
        };
        let text = |text: &str| Act::Write { text: text.into() };
        assert_eq!(write("src/a.rs"), text("src/a.rs "));
        assert_eq!(write("the plan.md"), text("`the plan.md` "));
    }

    #[test]
    fn a_few_lines_are_shown_and_no_name_that_hides_itself() {
        let files: Vec<String> = (0..50).map(|n| format!("f{n}.rs")).collect();
        let files = files.iter().map(String::as_str);
        assert_eq!(mentions("f", files, &BTreeSet::new()).picks.len(), FOUND);
        let hostile = ["a\u{1b}[2J", "a\nrm", "a\u{202e}sr.b", "a`b"];
        let menu = mentions("a", hostile.into_iter(), &BTreeSet::new());
        assert_eq!(menu, Menu::default());
    }

    #[test]
    fn letters_of_another_length_break_nothing() {
        for (asked, name) in [("i", "İi.md"), ("é", "É.md"), ("ß", "ẞ.md")] {
            let menu = mentions(asked, [name].into_iter(), &BTreeSet::new());
            assert_eq!(menu.picks.len(), 1, "{name}");
        }
    }
}
