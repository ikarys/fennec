//! Folders the user may pick, inside their home.

use crate::error::{ApiError, Result};
use crate::workspace::names::skipped;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// A folder the user may pick.
#[derive(Debug, Serialize)]
pub struct Folder {
    /// The folder's display name.
    pub name: String,
    /// The folder's path, shown relative to home.
    pub path: String,
}

/// A listing of folders inside a folder, or completing a name.
#[derive(Debug, Serialize)]
pub struct Folders {
    /// The listed folder's path, shown relative to home.
    pub path: String,
    /// The listed folder's parent, shown relative to home.
    pub parent: Option<String>,
    /// Whether the input named a complete folder.
    pub exact: bool,
    /// The folders to pick from.
    pub folders: Vec<Folder>,
}

/// Expands a leading `~` using the given home, never the environment.
fn expand(text: &str, home: &Path) -> PathBuf {
    if text == "~" {
        home.to_path_buf()
    } else if let Some(rest) = text.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(text)
    }
}

/// Canonicalizes a path, reporting failure with the given message.
fn canonicalize(path: &Path, message: &str) -> Result<PathBuf> {
    std::fs::canonicalize(path).map_err(|_| ApiError::invalid(message))
}

/// Splits a non-directory path into its parent and unfinished name.
fn unfinished(path: &Path) -> (PathBuf, String) {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        Some(_) => PathBuf::from("."),
        None => path.to_path_buf(),
    };
    (parent, name.to_lowercase())
}

/// Shows a path inside home as `~` relative, or empty for home itself.
pub fn shown(path: &Path, home: &Path) -> String {
    if path == home {
        String::new()
    } else if let Ok(relative) = path.strip_prefix(home) {
        format!("~/{}", relative.display())
    } else {
        path.display().to_string()
    }
}

/// Shows the parent of a folder inside home.
fn parent_shown(folder: &Path, home: &Path) -> String {
    match folder.parent() {
        Some(parent) => shown(parent, home),
        None => String::new(),
    }
}

/// Collects visible, non-skipped subfolder names matching a prefix.
fn collect_names(folder: &Path, start: &str) -> Result<Vec<String>> {
    let entries = std::fs::read_dir(folder)
        .map_err(|_| ApiError::invalid("This folder does not exist or cannot be read"))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry =
            entry.map_err(|_| ApiError::invalid("This folder does not exist or cannot be read"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || skipped(&name) || !entry.path().is_dir() {
            continue;
        }
        if !name.to_lowercase().starts_with(start) {
            continue;
        }
        names.push(name);
    }
    names.sort_by_cached_key(|name| name.to_lowercase());
    Ok(names)
}

/// Lists folders inside `text`, or completing its last unfinished name.
pub fn list(home: &Path, text: &str) -> Result<Folders> {
    let home = canonicalize(home, "This folder does not exist or cannot be read")?;
    let trimmed = text.trim();
    let raw = if trimmed.is_empty() {
        home.clone()
    } else {
        expand(trimmed, &home)
    };
    let (candidate, start) = if raw.is_dir() {
        (raw, String::new())
    } else {
        unfinished(&raw)
    };
    let folder = canonicalize(&candidate, "This folder does not exist or cannot be read")?;
    if folder != home && !folder.starts_with(&home) {
        return Err(ApiError::invalid(
            "Choose a folder inside your home directory",
        ));
    }
    let names = collect_names(&folder, &start)?;
    let folders = names
        .iter()
        .map(|name| Folder {
            name: name.clone(),
            path: shown(&folder.join(name), &home),
        })
        .collect();
    let parent = if folder == home {
        None
    } else {
        Some(parent_shown(&folder, &home))
    };
    Ok(Folders {
        path: shown(&folder, &home),
        parent,
        exact: start.is_empty(),
        folders,
    })
}

/// Opens a folder strictly inside home, expanding `~` with the given home.
pub fn open(home: &Path, text: &str) -> Result<PathBuf> {
    let home = canonicalize(home, "This folder does not exist")?;
    let trimmed = text.trim();
    let raw = if trimmed.is_empty() {
        home.clone()
    } else {
        expand(trimmed, &home)
    };
    let folder = canonicalize(&raw, "This folder does not exist")?;
    if !folder.is_dir() || folder == home || !folder.starts_with(&home) {
        return Err(ApiError::invalid(
            "Choose a folder inside your home directory, not the home itself",
        ));
    }
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Creates a temporary home directory and returns its guard and path.
    fn fixture() -> (TempDir, PathBuf) {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        (tmp, home)
    }

    /// Creates a directory, including any parents.
    fn mkdir(path: &Path) {
        fs::create_dir_all(path).unwrap();
    }

    /// Creates an empty file, including any parents.
    fn touch(path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, b"").unwrap();
    }

    /// Creates a symbolic link.
    fn symlink(target: &Path, link: &Path) {
        std::os::unix::fs::symlink(target, link).unwrap();
    }

    /// Extracts folder names for assertions.
    fn names(folders: &Folders) -> Vec<&str> {
        folders
            .folders
            .iter()
            .map(|folder| folder.name.as_str())
            .collect()
    }

    /// Formats an error for message assertions.
    fn message<T>(result: Result<T>) -> String {
        result.err().unwrap().message
    }

    /// Empty text lists home.
    #[test]
    fn lists_home_when_text_is_empty() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("alpha"));
        mkdir(&home.join("beta"));
        let folders = list(&home, "").unwrap();
        assert_eq!(folders.path, "");
        assert!(folders.parent.is_none());
        assert!(folders.exact);
        assert_eq!(names(&folders), vec!["alpha", "beta"]);
        assert_eq!(folders.folders[0].path, "~/alpha");
    }

    /// Whitespace text lists home.
    #[test]
    fn lists_home_when_text_is_whitespace() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("alpha"));
        let folders = list(&home, "   ").unwrap();
        assert_eq!(folders.path, "");
        assert!(folders.parent.is_none());
        assert_eq!(names(&folders), vec!["alpha"]);
    }

    /// Tilde lists home.
    #[test]
    fn lists_home_when_text_is_tilde() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("alpha"));
        let folders = list(&home, "~").unwrap();
        assert_eq!(folders.path, "");
        assert!(folders.parent.is_none());
        assert_eq!(names(&folders), vec!["alpha"]);
    }

    /// Tilde slash lists home.
    #[test]
    fn list_tilde_slash_is_home() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("alpha"));
        let folders = list(&home, "~/").unwrap();
        assert_eq!(folders.path, "");
        assert!(folders.parent.is_none());
        assert!(folders.exact);
    }

    /// A child named with tilde lists its folders.
    #[test]
    fn lists_child_with_tilde() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("child/alpha"));
        mkdir(&home.join("child/beta"));
        let folders = list(&home, "~/child").unwrap();
        assert_eq!(folders.path, "~/child");
        assert_eq!(folders.parent.as_deref(), Some(""));
        assert!(folders.exact);
        assert_eq!(names(&folders), vec!["alpha", "beta"]);
        assert_eq!(folders.folders[1].path, "~/child/beta");
    }

    /// A child named by absolute path lists its folders.
    #[test]
    fn lists_child_with_absolute_path() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("child/alpha"));
        let text = home.join("child").display().to_string();
        let folders = list(&home, &text).unwrap();
        assert_eq!(folders.path, "~/child");
        assert_eq!(names(&folders), vec!["alpha"]);
    }

    /// Whitespace around a tilde path is trimmed.
    #[test]
    fn list_trims_whitespace() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("child/alpha"));
        let folders = list(&home, "  ~/child  ").unwrap();
        assert_eq!(folders.path, "~/child");
        assert_eq!(names(&folders), vec!["alpha"]);
    }

    /// A grandchild shows its parent relative to home.
    #[test]
    fn lists_grandchild_and_parent() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("child/grand/leaf"));
        let folders = list(&home, "~/child/grand").unwrap();
        assert_eq!(folders.path, "~/child/grand");
        assert_eq!(folders.parent.as_deref(), Some("~/child"));
        assert_eq!(names(&folders), vec!["leaf"]);
        assert_eq!(folders.folders[0].path, "~/child/grand/leaf");
    }

    /// An unfinished name filters case-insensitively and is not exact.
    #[test]
    fn filters_by_unfinished_name_case_insensitively() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("sub/Apple"));
        mkdir(&home.join("sub/Apricot"));
        mkdir(&home.join("sub/banana"));
        let folders = list(&home, "~/sub/AP").unwrap();
        assert_eq!(folders.path, "~/sub");
        assert!(!folders.exact);
        assert_eq!(names(&folders), vec!["Apple", "Apricot"]);
    }

    /// A complete directory is exact.
    #[test]
    fn dir_is_exact_and_unfinished_is_not() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("sub/alpha"));
        assert!(list(&home, "~/sub").unwrap().exact);
        assert!(!list(&home, "~/sub/a").unwrap().exact);
    }

    /// Names sort case-insensitively.
    #[test]
    fn sorts_case_insensitively() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("sub/banana"));
        mkdir(&home.join("sub/Apple"));
        mkdir(&home.join("sub/cherry"));
        mkdir(&home.join("sub/Apricot"));
        let folders = list(&home, "~/sub").unwrap();
        assert_eq!(
            names(&folders),
            vec!["Apple", "Apricot", "banana", "cherry"]
        );
    }

    /// Hidden folders and files are not listed.
    #[test]
    fn hides_dotfolders_and_files() {
        let (_tmp, home) = fixture();
        mkdir(&home.join(".hidden"));
        mkdir(&home.join("visible"));
        touch(&home.join("file.txt"));
        let folders = list(&home, "").unwrap();
        assert_eq!(names(&folders), vec!["visible"]);
    }

    /// A nonexistent last name lists its parent filtered by that name.
    #[test]
    fn nonexistent_last_name_lists_parent_filtered() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("alpha"));
        mkdir(&home.join("alpine"));
        let folders = list(&home, "~/alp").unwrap();
        assert_eq!(folders.path, "");
        assert!(!folders.exact);
        assert_eq!(names(&folders), vec!["alpha", "alpine"]);
        let folders = list(&home, "~/nope").unwrap();
        assert_eq!(folders.path, "");
        assert!(!folders.exact);
        assert!(folders.folders.is_empty());
    }

    /// A nonexistent parent is an error.
    #[test]
    fn nonexistent_parent_is_error() {
        let (_tmp, home) = fixture();
        let err = message(list(&home, "~/nope/sub"));
        assert!(err.contains("This folder does not exist or cannot be read"));
    }

    /// A folder outside home is an error.
    #[test]
    fn outside_is_error() {
        let (tmp, home) = fixture();
        let outside = tmp.path().join("outside");
        mkdir(&outside);
        let err = message(list(&home, &outside.display().to_string()));
        assert!(err.contains("Choose a folder inside your home directory"));
    }

    /// A sibling sharing a name prefix is outside.
    #[test]
    fn sibling_prefix_is_outside() {
        let (tmp, home) = fixture();
        let sibling = tmp.path().join("home2");
        mkdir(&sibling);
        let err = message(list(&home, &sibling.display().to_string()));
        assert!(err.contains("Choose a folder inside your home directory"));
    }

    /// The parent of home is outside.
    #[test]
    fn parent_of_home_is_outside() {
        let (tmp, home) = fixture();
        let err = message(list(&home, &tmp.path().display().to_string()));
        assert!(err.contains("Choose a folder inside your home directory"));
    }

    /// A missing home is an error.
    #[test]
    fn home_canonicalize_failure_is_error() {
        let err = message(list(Path::new("/definitely-missing-fennec-home"), ""));
        assert!(err.contains("This folder does not exist or cannot be read"));
    }

    /// A symlinked child resolves to its target.
    #[test]
    fn symlink_child_resolves() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("child/alpha"));
        symlink(&home.join("child"), &home.join("alias"));
        let folders = list(&home, "~/alias").unwrap();
        assert_eq!(folders.path, "~/child");
        assert_eq!(names(&folders), vec!["alpha"]);
    }

    /// A symlink to outside is outside.
    #[test]
    fn symlink_to_outside_is_error() {
        let (tmp, home) = fixture();
        let outside = tmp.path().join("outside");
        mkdir(&outside);
        symlink(&outside, &home.join("link"));
        let err = message(list(&home, "~/link"));
        assert!(err.contains("Choose a folder inside your home directory"));
    }

    /// A symlinked home resolves for listing.
    #[test]
    fn list_home_symlink_resolves() {
        let (tmp, home) = fixture();
        mkdir(&home.join("alpha"));
        let link = tmp.path().join("home-link");
        symlink(&home, &link);
        let folders = list(&link, "").unwrap();
        assert_eq!(folders.path, "");
        assert_eq!(names(&folders), vec!["alpha"]);
    }

    /// A file as text uses its parent and filename.
    #[test]
    fn file_as_text_uses_parent_and_filename() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("alpha"));
        mkdir(&home.join("alpine"));
        touch(&home.join("alpha.txt"));
        let folders = list(&home, "~/alpha.txt").unwrap();
        assert_eq!(folders.path, "");
        assert!(!folders.exact);
        assert!(folders.folders.is_empty());
    }

    /// Opening a child with tilde returns its canonical path.
    #[test]
    fn opens_child_with_tilde() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("child"));
        let opened = open(&home, "~/child").unwrap();
        assert_eq!(opened, fs::canonicalize(home.join("child")).unwrap());
    }

    /// Opening a child by absolute path returns its canonical path.
    #[test]
    fn opens_child_with_absolute_path() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("child"));
        let opened = open(&home, &home.join("child").display().to_string()).unwrap();
        assert_eq!(opened, fs::canonicalize(home.join("child")).unwrap());
    }

    /// Opening trims whitespace and trailing slashes.
    #[test]
    fn opens_child_with_trailing_slash_and_whitespace() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("child"));
        let opened = open(&home, "  ~/child/  ").unwrap();
        assert_eq!(opened, fs::canonicalize(home.join("child")).unwrap());
    }

    /// Opening a dot child returns the child.
    #[test]
    fn opens_dot_child() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("child"));
        let opened = open(&home, "~/child/.").unwrap();
        assert_eq!(opened, fs::canonicalize(home.join("child")).unwrap());
    }

    /// Tilde itself is the home itself.
    #[test]
    fn tilde_is_home_itself_error() {
        let (_tmp, home) = fixture();
        let err = message(open(&home, "~"));
        assert!(err.contains("not the home itself"));
    }

    /// Tilde slash is the home itself.
    #[test]
    fn tilde_slash_is_home_itself_error() {
        let (_tmp, home) = fixture();
        let err = message(open(&home, "~/"));
        assert!(err.contains("not the home itself"));
    }

    /// Home by absolute path is the home itself.
    #[test]
    fn home_absolute_is_error() {
        let (_tmp, home) = fixture();
        let err = message(open(&home, &home.display().to_string()));
        assert!(err.contains("not the home itself"));
    }

    /// Empty text is the home itself.
    #[test]
    fn empty_is_home_itself_error() {
        let (_tmp, home) = fixture();
        let err = message(open(&home, ""));
        assert!(err.contains("not the home itself"));
    }

    /// A nonexistent folder is missing.
    #[test]
    fn nonexistent_is_missing_error() {
        let (_tmp, home) = fixture();
        let err = message(open(&home, "~/nope"));
        assert!(err.contains("This folder does not exist"));
    }

    /// A file is not a folder.
    #[test]
    fn file_is_not_a_folder_error() {
        let (_tmp, home) = fixture();
        touch(&home.join("file.txt"));
        let err = message(open(&home, "~/file.txt"));
        assert!(err.contains("not the home itself"));
    }

    /// A folder outside home is an error.
    #[test]
    fn open_outside_is_error() {
        let (tmp, home) = fixture();
        let outside = tmp.path().join("outside");
        mkdir(&outside);
        let err = message(open(&home, &outside.display().to_string()));
        assert!(err.contains("not the home itself"));
    }

    /// The parent of home is outside.
    #[test]
    fn open_parent_of_home_is_error() {
        let (tmp, home) = fixture();
        let err = message(open(&home, &tmp.path().display().to_string()));
        assert!(err.contains("not the home itself"));
    }

    /// A sibling sharing a name prefix is outside.
    #[test]
    fn open_sibling_prefix_is_outside() {
        let (tmp, home) = fixture();
        let sibling = tmp.path().join("home2");
        mkdir(&sibling);
        let err = message(open(&home, &sibling.display().to_string()));
        assert!(err.contains("not the home itself"));
    }

    /// A symlink inside to inside opens its target.
    #[test]
    fn symlink_inside_to_inside_ok() {
        let (_tmp, home) = fixture();
        mkdir(&home.join("child"));
        symlink(&home.join("child"), &home.join("alias"));
        let opened = open(&home, "~/alias").unwrap();
        assert_eq!(opened, fs::canonicalize(home.join("child")).unwrap());
    }

    /// A symlink inside to outside is outside.
    #[test]
    fn symlink_inside_to_outside_error() {
        let (tmp, home) = fixture();
        let outside = tmp.path().join("outside");
        mkdir(&outside);
        symlink(&outside, &home.join("alias"));
        let err = message(open(&home, "~/alias"));
        assert!(err.contains("not the home itself"));
    }

    /// A symlinked home resolves for opening.
    #[test]
    fn open_home_symlink_resolves() {
        let (tmp, home) = fixture();
        mkdir(&home.join("child"));
        let link = tmp.path().join("home-link");
        symlink(&home, &link);
        let opened = open(&link, "~/child").unwrap();
        assert_eq!(opened, fs::canonicalize(home.join("child")).unwrap());
    }

    /// A missing home is missing.
    #[test]
    fn open_home_missing_is_missing_error() {
        let err = message(open(
            Path::new("/definitely-missing-fennec-home"),
            "~/child",
        ));
        assert!(err.contains("This folder does not exist"));
    }
}
