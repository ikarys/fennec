//! Reads a file, a picture or a folder.

use std::path::{Path, PathBuf};

use fennec_core::step::Gave;
use serde_json::{Value, json};

use crate::tools::args::Args;
use crate::tools::line::short;
use crate::tools::{Output, Tool, files};

/// Lines given at once.
const LINES: usize = 2000;
/// Bytes given at once.
const BYTES: usize = 50_000;
/// Entries of a folder given at once.
const ENTRIES: usize = 300;
/// Largest picture given to the model.
const PICTURE: usize = 5_000_000;

/// The tool.
pub struct Read {
    /// The folder of the work.
    pub work: PathBuf,
    /// The model can look at pictures.
    pub sees: bool,
}

impl Tool for Read {
    fn name(&self) -> &'static str {
        "read"
    }

    fn about(&self) -> &'static str {
        "Reads a file with its lines numbered, shows a picture (png, jpeg, gif, webp), or lists a folder. For a large \
         file, find the place with grep first, then read only that range."
    }

    fn takes(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "File or folder, from /work or absolute" },
                "offset": { "type": "integer", "description": "First line, from 1" },
                "limit": { "type": "integer", "description": "How many lines, 2000 at most" },
            },
            "required": ["path"],
        })
    }

    fn run(&self, args: &Args) -> Result<Output, String> {
        let path = files::locate(&self.work, args.text("path")?);
        if path.is_dir() {
            return folder(&path).map(Output::from);
        }
        let bytes = files::bytes(&path)?;
        if let Some(mime) = picture(&bytes) {
            return self.look(&path, mime, bytes);
        }
        let text = String::from_utf8(bytes).map_err(|error| {
            let size = error.as_bytes().len();
            format!("{} is not a text file ({size} bytes).", path.display())
        })?;
        let limit = args.count("limit").unwrap_or(LINES).clamp(1, LINES);
        let first = args.count("offset").unwrap_or(1).max(1);
        let (text, count) = lines(&text, first, limit)?;
        Ok(Output {
            gave: Gave::Counted { count },
            ..Output::from(text)
        })
    }
}

impl Read {
    /// Shows a picture.
    fn look(&self, path: &Path, mime: &'static str, bytes: Vec<u8>) -> Result<Output, String> {
        let (name, size) = (path.display(), bytes.len());
        if !self.sees {
            return Err(format!(
                "{name} is a picture, and the model in use cannot see pictures."
            ));
        }
        if size > PICTURE {
            return Err(format!(
                "{name} is too large to be shown ({size} bytes). Make a smaller copy in /tmp and read that one."
            ));
        }
        Ok(Output {
            text: format!("{name}: {mime}, {size} bytes."),
            picture: Some((mime, bytes)),
            ..Output::default()
        })
    }
}

/// Lines from `first` on, numbered, with what to do to read the rest. Then how many they are.
fn lines(text: &str, first: usize, limit: usize) -> Result<(String, usize), String> {
    let total = text.lines().count();
    if total == 0 {
        return Ok(("(empty file)".into(), 0));
    }
    if first > total {
        return Err(format!("The file has only {total} lines."));
    }
    let mut given = String::new();
    let mut last = first - 1;
    for line in text.lines().skip(first - 1).take(limit) {
        let line = format!("{}\t{}\n", last + 1, short(line));
        if !given.is_empty() && given.len() + line.len() > BYTES {
            break;
        }
        given.push_str(&line);
        last += 1;
    }
    if last < total {
        given.push_str(&format!(
            "[Lines {first} to {last} of {total}. Read on with offset {}.]",
            last + 1
        ));
    }
    Ok((given, last + 1 - first))
}

/// Names in a folder, folders with a slash.
fn folder(path: &Path) -> Result<String, String> {
    let entries = path
        .read_dir()
        .map_err(|error| files::failed("read", path, &error))?;
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_dir() {
                name + "/"
            } else {
                name
            }
        })
        .collect();
    names.sort();
    let total = names.len();
    if total == 0 {
        return Ok("(empty folder)".into());
    }
    names.truncate(ENTRIES);
    if total > ENTRIES {
        names.push(format!("[{} more]", total - ENTRIES));
    }
    Ok(names.join("\n"))
}

/// The type of a picture, from its first bytes.
fn picture(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::{args, run};

    fn reader(work: &Path) -> Read {
        Read {
            work: work.into(),
            sees: true,
        }
    }

    #[test]
    fn a_range_is_numbered_and_says_how_to_go_on() {
        let work = tempfile::tempdir().unwrap();
        std::fs::write(work.path().join("a"), "one\ntwo\nthree\nfour").unwrap();
        let read = |given| run(&reader(work.path()), given);
        let range = read(json!({ "path": "a", "offset": 2, "limit": 2 })).unwrap();
        assert_eq!(
            range,
            "2\ttwo\n3\tthree\n[Lines 2 to 3 of 4. Read on with offset 4.]"
        );
        assert!(read(json!({ "path": "a" })).unwrap().ends_with("4\tfour\n"));
        assert!(
            read(json!({ "path": "a", "offset": 9 }))
                .unwrap_err()
                .contains("only 4")
        );
    }

    #[test]
    fn a_huge_file_is_given_in_parts() {
        let long = lines(&"x".repeat(9000), 1, LINES).unwrap().0;
        assert!(long.len() < crate::tools::line::LONGEST + 50 && long.contains("[line cut]"));
        let (many, count) =
            lines(&format!("{}\n", "y".repeat(1000)).repeat(200), 1, LINES).unwrap();
        assert_eq!(count, many.lines().count() - 1);
        assert!(many.len() < BYTES + 100 && many.contains("Read on with offset"));
    }

    #[test]
    fn a_folder_is_listed() {
        let work = tempfile::tempdir().unwrap();
        files::write(&work.path().join("src/a.rs"), "").unwrap();
        files::write(&work.path().join("b"), "").unwrap();
        assert_eq!(
            run(&reader(work.path()), json!({ "path": "." })).unwrap(),
            "b\nsrc/"
        );
    }

    #[test]
    fn a_picture_is_shown_to_a_model_that_sees() {
        let work = tempfile::tempdir().unwrap();
        std::fs::write(work.path().join("a.png"), b"\x89PNG....").unwrap();
        let given = args(json!({ "path": "a.png" }));
        let shown = reader(work.path()).run(&given).unwrap();
        assert_eq!(shown.picture.unwrap().0, "image/png");
        let blind = Read {
            sees: false,
            ..reader(work.path())
        };
        assert!(blind.run(&given).unwrap_err().contains("cannot see"));
    }
}
