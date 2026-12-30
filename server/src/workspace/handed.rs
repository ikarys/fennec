//! The files the user hands with a message: a picture pasted in the line, a document dropped on it.

use std::fs;
use std::path::Path;

use fennec_core::handed::{self, Handed};

use crate::error::{ApiError, Result};
use crate::workspace::names::{PICTURES, skipped};

/// The name of a file that has none.
const NAMELESS: &str = "file";

/// Keeps a file in the copy the agent works in, and gives its path there. The name is the user's, made safe: it
/// never leaves the folder, and never takes the place of a file that is there.
pub fn keep(work: &Path, name: &str, bytes: &[u8]) -> Result<String> {
    // Before its dot goes: `.env` is one of them.
    let secret = skipped(last(name));
    let (given, name) = (last(name), safe(name));
    if secret || skipped(&name) {
        return Err(ApiError::invalid(format!(
            "{given} is named like a file that holds secrets: the agent is not given those"
        )));
    }
    let folder = work.join(PICTURES);
    fs::create_dir_all(&folder)?;
    let name = free(&folder, &name);
    fs::write(folder.join(&name), bytes)?;
    Ok(format!("{PICTURES}/{name}"))
}

/// The text of a message, from its words and the files that go with it, which must be there.
pub fn named(work: &Path, words: &str, files: &[String]) -> Result<String> {
    let kept = |path: &str| Handed::at(path).is_some() && work.join(path).is_file();
    if let Some(path) = files.iter().find(|path| !kept(path)) {
        return Err(ApiError::invalid(format!(
            "{path} is no longer there: add it again"
        )));
    }
    if words.trim().is_empty() && files.is_empty() {
        return Err(ApiError::invalid("Write something first"));
    }
    Ok(handed::join(words, files))
}

/// A name without the folders it was in.
fn last(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or_default()
}

/// The last part of a name, with only letters, digits, `.`, `-` and `_`, and no dot in front.
fn safe(name: &str) -> String {
    let kept: String = last(name)
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect();
    match kept.trim_start_matches('.') {
        "" => NAMELESS.into(),
        kept => kept.into(),
    }
}

/// This name, or the first one with a number that no file of the folder has.
fn free(folder: &Path, name: &str) -> String {
    let (stem, ending) = match name.rsplit_once('.') {
        Some((stem, ending)) if !stem.is_empty() => (stem, format!(".{ending}")),
        _ => (name, String::new()),
    };
    let numbered = (2..).map(|n| format!("{stem}-{n}{ending}"));
    std::iter::once(name.to_owned())
        .chain(numbered)
        .find(|name| !folder.join(name).exists())
        .unwrap_or_else(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_kept_with_the_pictures_under_its_name() {
        let work = tempfile::tempdir().unwrap();
        let path = keep(work.path(), "Capture d'écran.png", b"png").unwrap();
        assert_eq!(path, ".fennec/Capture-d-écran.png");
        assert_eq!(fs::read(work.path().join(&path)).unwrap(), b"png");
    }

    #[test]
    fn a_second_file_of_the_same_name_takes_a_number() {
        let work = tempfile::tempdir().unwrap();
        let names: Vec<String> = ["image.png", "image.png", "image.png", "notes", "notes"]
            .iter()
            .map(|name| keep(work.path(), name, b"x").unwrap())
            .collect();
        assert_eq!(
            names,
            [
                ".fennec/image.png",
                ".fennec/image-2.png",
                ".fennec/image-3.png",
                ".fennec/notes",
                ".fennec/notes-2"
            ]
        );
    }

    #[test]
    fn a_message_only_names_files_that_were_handed_over() {
        let work = tempfile::tempdir().unwrap();
        let path = keep(work.path(), "a.png", b"png").unwrap();
        fs::write(work.path().join("b.png"), "own").unwrap();
        let named = |words: &str, path: &str| named(work.path(), words, &[path.to_owned()]);
        assert_eq!(named("Look", &path).unwrap(), "Look\n\n.fennec/a.png");
        assert_eq!(named(" ", &path).unwrap(), ".fennec/a.png");
        for other in [".fennec/gone.png", "b.png", ".fennec/../b.png"] {
            assert_eq!(named("Look", other).unwrap_err().status, 400, "{other}");
        }
        assert!(super::named(work.path(), " ", &[]).is_err());
    }

    #[test]
    fn a_name_never_leaves_the_folder() {
        let work = tempfile::tempdir().unwrap();
        for (given, kept) in [
            ("../../etc/passwd", ".fennec/passwd"),
            ("C:\\Users\\me\\a b.txt", ".fennec/a-b.txt"),
            ("..", ".fennec/file"),
            ("", ".fennec/file-2"),
            (".hidden", ".fennec/hidden"),
        ] {
            assert_eq!(keep(work.path(), given, b"x").unwrap(), kept, "{given}");
        }
    }

    #[test]
    fn a_file_named_as_a_secret_is_refused() {
        let work = tempfile::tempdir().unwrap();
        for name in [".env", "server.key", "my-credentials.json"] {
            assert_eq!(
                keep(work.path(), name, b"x").unwrap_err().status,
                400,
                "{name}"
            );
        }
        assert!(!work.path().join(PICTURES).exists());
    }
}
