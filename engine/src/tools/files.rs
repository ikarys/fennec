//! What the tools on files share: where they are, and what is said when they cannot be used.

use std::io;
use std::path::{Path, PathBuf};

/// Where a path leads: from the folder of the work, unless it is absolute.
pub fn locate(work: &Path, path: &str) -> PathBuf {
    work.join(path.trim())
}

/// Reads a text file. The error is for the model.
pub fn text(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|error| failed("read", path, &error))?;
    String::from_utf8(bytes).map_err(|_| format!("{} is not a text file.", path.display()))
}

/// Writes a file, and the folders that lead to it.
pub fn write(path: &Path, content: impl AsRef<[u8]>) -> Result<(), String> {
    let parent = path.parent().map_or(Ok(()), std::fs::create_dir_all);
    parent
        .and_then(|()| std::fs::write(path, content))
        .map_err(|error| failed("write", path, &error))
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
    }
}
