//! What the tools on files share: where they are, and what is said when they cannot be used.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};

use fennec_core::changes::compare;
use fennec_core::step::{Detail, Form, Gave};

use crate::tools::Output;

/// Largest file read whole, in bytes.
const LARGEST: u64 = 50_000_000;

/// Where a path leads: from the folder of the work, unless it is absolute.
pub fn locate(work: &Path, path: &str) -> PathBuf {
    work.join(path.trim())
}

/// Where to keep what comes from `source`, a command or an address. Always the same place for the same source, so that
/// two same results look the same, and that what the model was told is still true later.
pub fn kept(folder: &Path, source: &str, extension: &str) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    source.hash(&mut hasher);
    folder.join(format!("{:016x}.{extension}", hasher.finish()))
}

/// Reads a file whole. The error is for the model.
pub fn bytes(path: &Path) -> Result<Vec<u8>, String> {
    // Looked at before it is opened: a pipe would wait for ever, and a device has no end.
    let about = std::fs::metadata(path).map_err(|error| failed("read", path, &error))?;
    if !about.is_file() {
        return Err(format!("{} is not a file.", path.display()));
    }
    if about.len() > LARGEST {
        return Err(format!(
            "{} is too large to be read ({} bytes). Search it with grep.",
            path.display(),
            about.len()
        ));
    }
    std::fs::read(path).map_err(|error| failed("read", path, &error))
}

/// Reads a text file. The error is for the model.
pub fn text(path: &Path) -> Result<String, String> {
    let bytes = bytes(path)?;
    String::from_utf8(bytes).map_err(|_| format!("{} is not a text file.", path.display()))
}

/// Writes a file, and the folders that lead to it.
pub fn write(path: &Path, content: impl AsRef<[u8]>) -> Result<(), String> {
    let parent = path.parent().map_or(Ok(()), std::fs::create_dir_all);
    parent
        .and_then(|()| std::fs::write(path, content))
        .map_err(|error| failed("write", path, &error))
}

/// Writes a new text in a file, in place of `old`. `said` is for the model.
pub fn change(
    work: &Path,
    path: &Path,
    old: &str,
    new: &str,
    said: String,
) -> Result<Output, String> {
    write(path, new)?;
    let name = path
        .strip_prefix(work)
        .unwrap_or(path)
        .display()
        .to_string();
    let (added, removed, diff) = compare(&name, old, new);
    Ok(Output {
        gave: Gave::Changed {
            path: name,
            added,
            removed,
        },
        shown: Some(Detail::new(Form::Diff, &diff)),
        ..Output::from(said)
    })
}

/// Why a file cannot be used, with the names that look like it when it does not exist.
pub fn failed(what: &str, path: &Path, error: &io::Error) -> String {
    let mut said = format!("Cannot {what} {}: {error}.", path.display());
    if error.kind() == io::ErrorKind::NotFound {
        let near = near(path);
        if !near.is_empty() {
            said.push_str(&format!(" Did you mean {}?", near.join(" or ")));
        }
    }
    said
}

/// Files of the same folder whose name holds the one asked, or the other way round.
fn near(path: &Path) -> Vec<String> {
    let name = |path: &Path| {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        name.to_lowercase()
    };
    let asked = name(path);
    let entries = path.parent().and_then(|folder| folder.read_dir().ok());
    let mut near: Vec<String> = entries
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|entry| {
            let name = name(entry);
            !asked.is_empty() && (name.contains(&asked) || asked.contains(&name))
        })
        .map(|entry| entry.display().to_string())
        .collect();
    near.sort();
    near.truncate(3);
    near
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_in_the_work_unless_it_is_absolute() {
        let work = Path::new("/work");
        assert_eq!(locate(work, " src/a.rs"), Path::new("/work/src/a.rs"));
        assert_eq!(locate(work, "/tmp/a"), Path::new("/tmp/a"));
    }

    #[test]
    fn a_missing_file_names_the_ones_that_look_like_it() {
        let work = tempfile::tempdir().unwrap();
        write(&work.path().join("deep/config.toml"), "").unwrap();
        let error = text(&work.path().join("deep/config.yaml")).unwrap_err();
        assert!(error.contains("Did you mean") && error.contains("config.toml"));
    }

    #[test]
    fn a_file_that_is_not_text_is_refused() {
        let work = tempfile::tempdir().unwrap();
        let path = work.path().join("a");
        std::fs::write(&path, [0xff, 0x00]).unwrap();
        assert!(text(&path).unwrap_err().contains("not a text file"));
        assert!(
            text(Path::new("/dev/zero"))
                .unwrap_err()
                .contains("not a file")
        );
        std::fs::File::create(&path)
            .unwrap()
            .set_len(LARGEST + 1)
            .unwrap();
        assert!(text(&path).unwrap_err().contains("too large"));
    }
}
