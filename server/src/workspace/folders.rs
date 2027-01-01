//! Folders the user may pick or make, in the places of this machine that are theirs.

use crate::error::{ApiError, Result};
use crate::workspace::names::skipped;
use crate::workspace::places::Places;
use serde::Serialize;
use std::fs::DirEntry;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Where Windows keeps what was deleted: on each disk, and never a project.
const BIN: &str = "$recycle.bin";
/// Longest name of a folder, in bytes.
const LONGEST: usize = 255;
/// What Windows takes in no name.
const UNFIT: [char; 7] = ['<', '>', ':', '"', '|', '?', '*'];
/// Names that are devices for Windows, alone or before a dot. `COM` and `LPT` come with a digit.
const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];

/// A folder the user may pick.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Folder {
    /// The folder's display name.
    pub name: String,
    /// The folder's path, shown relative to home.
    pub path: String,
}

/// A place to start from.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Start {
    /// The place itself.
    #[serde(flatten)]
    pub folder: Folder,
    /// Whether the listed folder is in it.
    pub here: bool,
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
    /// The name that no folder has yet, as it was typed, "" when the input named a complete folder.
    pub unfinished: String,
    /// The places to start from.
    pub places: Vec<Start>,
    /// The folders from the place down to the listed one, without the place.
    pub trail: Vec<Folder>,
    /// The folders to pick from.
    pub folders: Vec<Folder>,
}

/// Expands a leading `~` using the given home, never the environment. Nothing typed is the home.
fn expand(text: &str, home: &Path) -> PathBuf {
    let text = text.trim();
    if text.is_empty() || text == "~" {
        home.to_path_buf()
    } else if let Some(rest) = text.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(text)
    }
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
    (parent, name)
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

/// A name that is never in a listing.
fn unlisted(name: &str) -> bool {
    name.starts_with('.') || skipped(name) || name.to_lowercase() == BIN
}

/// Whether an entry is a folder, or a link to one. Only a link is looked at: on a disk of Windows each look takes
/// milliseconds.
fn is_folder(entry: &DirEntry) -> bool {
    match entry.file_type() {
        Ok(kind) if kind.is_symlink() => entry.path().is_dir(),
        kind => kind.is_ok_and(|kind| kind.is_dir()),
    }
}

/// Collects visible, non-skipped subfolder names matching a prefix.
fn collect_names(folder: &Path, start: &str) -> Result<Vec<String>> {
    let start = start.to_lowercase();
    let entries = std::fs::read_dir(folder)
        .map_err(|_| ApiError::invalid("This folder does not exist or cannot be read"))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry =
            entry.map_err(|_| ApiError::invalid("This folder does not exist or cannot be read"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if unlisted(&name) || !name.to_lowercase().starts_with(&start) || !is_folder(&entry) {
            continue;
        }
        names.push(name);
    }
    names.sort_by_cached_key(|name| name.to_lowercase());
    Ok(names)
}

/// Enters a folder to look in it, or to make one there.
fn enter(places: &Places, path: &Path) -> Result<PathBuf> {
    places.enter(path, &format!("Choose a folder {}", places.told()))
}

/// Lists folders inside `text`, or completing its last unfinished name.
pub fn list(places: &Places, text: &str) -> Result<Folders> {
    let raw = expand(text, places.home());
    let (candidate, start) = if raw.is_dir() {
        (raw, String::new())
    } else {
        unfinished(&raw)
    };
    look(places, &enter(places, &candidate)?, start)
}

/// Lists the folders of one that was entered whose name starts with `start`.
fn look(places: &Places, folder: &Path, start: String) -> Result<Folders> {
    let named = |path: &Path, name: String| Folder {
        name,
        path: shown(path, places.home()),
    };
    let place = places.holding(folder);
    let mut above: Vec<&Path> = folder
        .ancestors()
        .take_while(|path| Some(*path) != place)
        .collect();
    above.reverse();
    let trail = above.iter().map(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        named(path, name.into_owned())
    });
    let starts = places.named().map(|(name, path)| Start {
        folder: named(path, name),
        here: Some(path) == place,
    });
    let found = collect_names(folder, &start)?.into_iter();
    Ok(Folders {
        path: shown(folder, places.home()),
        parent: folder
            .parent()
            .filter(|_| !above.is_empty())
            .map(|parent| shown(parent, places.home())),
        exact: start.is_empty(),
        unfinished: start,
        places: starts.collect(),
        trail: trail.collect(),
        folders: found.map(|name| named(&folder.join(&name), name)).collect(),
    })
}

/// Opens a folder strictly inside a place, expanding `~` with its home.
pub fn open(places: &Places, text: &str) -> Result<PathBuf> {
    let refusal = format!(
        "Choose a folder {}, not the home itself nor a whole disk",
        places.told()
    );
    let folder = places.enter(&expand(text, places.home()), &refusal)?;
    if !folder.is_dir() || places.holding(&folder) == Some(&folder) {
        return Err(ApiError::invalid(refusal));
    }
    Ok(folder)
}

/// Makes a folder inside another one, and lists it. Nothing that is there is touched.
pub fn create(places: &Places, inside: &str, name: &str) -> Result<Folders> {
    let inside = enter(places, &expand(inside, places.home()))?;
    let name = name.trim();
    if let Some(refusal) = refusal(name, places.is_on_disk(&inside)) {
        return Err(ApiError::invalid(refusal));
    }
    let folder = inside.join(name);
    std::fs::create_dir(&folder).map_err(|error| match error.kind() {
        ErrorKind::AlreadyExists => ApiError::busy(format!("{name} is already there")),
        ErrorKind::PermissionDenied => ApiError::invalid("You have no right to write here"),
        _ => ApiError::invalid(format!("This folder could not be made: {error}")),
    })?;
    look(places, &folder, String::new())
}

/// Why a folder cannot have this name, if so.
fn refusal(name: &str, on_disk: bool) -> Option<&'static str> {
    if name.is_empty() {
        Some("Give it a name")
    } else if name.contains(['/', '\\']) || name.contains(char::is_control) {
        Some("A name has no / nor \\ in it: make one folder at a time")
    } else if name.len() > LONGEST {
        Some("This name is too long")
    } else if unlisted(name) {
        Some("Fennec does not show folders with such a name: choose another one")
    } else if on_disk && (name.contains(UNFIT) || name.ends_with('.') || is_device(name)) {
        Some("Windows does not take this name")
    } else {
        None
    }
}

/// A name that is a device for Windows.
fn is_device(name: &str) -> bool {
    let name = name.to_lowercase();
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let numbered = stem
        .strip_prefix("com")
        .or_else(|| stem.strip_prefix("lpt"));
    DEVICES.contains(&stem) || numbered.is_some_and(|rest| matches!(rest.as_bytes(), [b'1'..=b'9']))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Lists from a home alone.
    fn list(home: &Path, text: &str) -> Result<Folders> {
        super::list(&Places::new(home, Vec::new())?, text)
    }

    /// Opens from a home alone.
    fn open(home: &Path, text: &str) -> Result<PathBuf> {
        super::open(&Places::new(home, Vec::new())?, text)
    }

    /// A home and two disks beside it, with a folder in each and one that is in no place.
    fn machine() -> (TempDir, PathBuf, Places) {
        let (tmp, home) = fixture();
        let root = tmp.path().canonicalize().unwrap();
        for folder in ["home/alpha", "c/Users/Tony", "d/Games", "wsl/inside"] {
            mkdir(&root.join(folder));
        }
        let places = Places::new(&home, vec![root.join("c"), root.join("d")]).unwrap();
        (tmp, root, places)
    }

    /// The name and the path of each folder.
    fn pairs(folders: &[Folder]) -> Vec<(&str, String)> {
        let folders = folders.iter();
        folders
            .map(|folder| (folder.name.as_str(), folder.path.clone()))
            .collect()
    }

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

    /// A disk is a place: it is listed, and what it holds can be opened.
    #[test]
    fn a_folder_of_a_disk_is_listed_and_opened() {
        let (_tmp, root, places) = machine();
        let disk = root.join("c").display().to_string();
        let folders = super::list(&places, &disk).unwrap();
        assert_eq!((folders.path.as_str(), &folders.parent), (&*disk, &None));
        assert_eq!(names(&folders), ["Users"]);
        let inside = format!("{disk}/Users/Tony");
        assert_eq!(folders.folders[0].path, format!("{disk}/Users"));
        assert_eq!(
            super::open(&places, &inside).unwrap(),
            root.join("c/Users/Tony")
        );
        let err = message(super::open(&places, &disk));
        assert!(err.contains("nor a whole disk"), "{err}");
    }

    /// The places and the way down tell where one is, from the home as from a disk.
    #[test]
    fn the_places_and_the_trail_say_where_one_is() {
        let (_tmp, root, places) = machine();
        let here = |folders: &Folders| {
            let starts = folders.places.iter();
            starts
                .map(|start| (start.folder.name.clone(), start.here))
                .collect::<Vec<_>>()
        };
        let said = |home, c, d| [("Home".into(), home), ("C:".into(), c), ("D:".into(), d)];
        let folders = super::list(&places, "~/alpha").unwrap();
        assert_eq!(here(&folders), said(true, false, false));
        assert_eq!(pairs(&folders.trail), [("alpha", "~/alpha".into())]);
        let disk = root.join("c").display().to_string();
        let folders = super::list(&places, &format!("{disk}/Users/to")).unwrap();
        assert_eq!(here(&folders), said(false, true, false));
        assert_eq!(pairs(&folders.trail), [("Users", format!("{disk}/Users"))]);
        assert_eq!(folders.parent, Some(disk));
        let folders = super::list(&places, "").unwrap();
        assert!(folders.trail.is_empty() && folders.parent.is_none());
    }

    /// Nothing leads out of the places: neither a path, nor `..`, nor a link, from the home or from a disk.
    #[test]
    fn nothing_else_of_the_machine_is_reached() {
        let (_tmp, root, places) = machine();
        symlink(&root.join("wsl"), &root.join("home/link"));
        symlink(Path::new("/etc"), &root.join("c/link"));
        let at = |path: &str| root.join(path).display().to_string();
        for text in [
            "/".into(),
            "/etc".into(),
            at(""),
            at("wsl"),
            at("wsl/inside"),
            at("c/.."),
            at("c/../wsl"),
            at("c/link"),
            "~/..".into(),
            "~/link".into(),
            "~/link/inside".into(),
        ] {
            for err in [
                message(super::list(&places, &text)),
                message(super::open(&places, &text)),
                message(create(&places, &text, "new")),
            ] {
                assert!(
                    err.starts_with("Choose a folder inside your home"),
                    "{text}: {err}"
                );
            }
        }
        assert!(!root.join("wsl/new").exists());
    }

    /// A link from the home to a disk leads to a place that is allowed.
    #[test]
    fn a_link_between_two_places_is_followed() {
        let (_tmp, root, places) = machine();
        symlink(&root.join("d/Games"), &root.join("home/games"));
        let opened = super::open(&places, "~/games").unwrap();
        assert_eq!(opened, root.join("d/Games"));
    }

    /// The bin of Windows is not listed.
    #[test]
    fn the_bin_of_windows_is_not_listed() {
        let (_tmp, root, places) = machine();
        mkdir(&root.join("d/$RECYCLE.BIN"));
        let folders = super::list(&places, &root.join("d").display().to_string()).unwrap();
        assert_eq!(names(&folders), ["Games"]);
    }

    /// What is typed after the last folder is given back as it was typed.
    #[test]
    fn an_unfinished_name_is_given_back() {
        let (_tmp, _root, places) = machine();
        let unfinished = |text| super::list(&places, text).unwrap().unfinished;
        assert_eq!(unfinished("~/alpha/My Shop"), "My Shop");
        assert_eq!(unfinished("~/alpha"), "");
    }

    /// A folder is made where it was asked, and shown.
    #[test]
    fn a_folder_is_made_and_shown() {
        let (_tmp, root, places) = machine();
        let made = create(&places, "~/alpha", " My shop ").unwrap();
        assert_eq!(made.path, "~/alpha/My shop");
        assert_eq!(made.parent.as_deref(), Some("~/alpha"));
        assert!(made.exact && made.folders.is_empty());
        assert!(root.join("home/alpha/My shop").is_dir());
        assert_eq!(create(&places, "", "top").unwrap().path, "~/top");
        let disk = root.join("d").display().to_string();
        create(&places, &disk, "shop").unwrap();
        assert!(root.join("d/shop").is_dir());
    }

    /// What is there stays as it is, a file as well as a folder.
    #[test]
    fn a_folder_never_takes_the_place_of_something() {
        let (_tmp, root, places) = machine();
        touch(&root.join("home/alpha/notes"));
        symlink(Path::new("/gone"), &root.join("home/alpha/broken"));
        for (inside, name) in [("", "alpha"), ("~/alpha", "notes"), ("~/alpha", "broken")] {
            let error = create(&places, inside, name).err().unwrap();
            assert_eq!(error.status, 409);
            assert_eq!(error.message, format!("{name} is already there"));
        }
        assert!(root.join("home/alpha/notes").is_file());
        let err = message(create(&places, "~/gone", "new"));
        assert!(err.contains("does not exist"), "{err}");
        assert!(!root.join("home/gone").exists());
    }

    /// A hostile name makes nothing, here nor elsewhere.
    #[test]
    fn a_name_that_is_not_one_makes_nothing() {
        let (_tmp, root, places) = machine();
        let long = "é".repeat(128);
        for name in [
            "",
            "  ",
            ".",
            "..",
            ".hidden",
            "a/b",
            "/tmp/x",
            "../x",
            "a\\b",
            "a\0b",
            "a\nb",
            "node_modules",
            "my secrets",
            "$Recycle.Bin",
            &long,
        ] {
            assert_eq!(
                create(&places, "~/alpha", name).err().unwrap().status,
                400,
                "{name:?}"
            );
        }
        assert_eq!(fs::read_dir(root.join("home/alpha")).unwrap().count(), 0);
        assert!(!root.join("home/x").exists());
    }

    /// On a disk, the names that Windows could not open again are refused. In the home they are fine.
    #[test]
    fn a_disk_only_takes_the_names_of_windows() {
        let (_tmp, root, places) = machine();
        let disk = root.join("d").display().to_string();
        for name in ["a:b", "what?", "end.", "NUL", "con.txt", "Com1", "lpt9 .x"] {
            let err = message(create(&places, &disk, name));
            assert_eq!(err, "Windows does not take this name", "{name}");
            create(&places, "~/alpha", name).unwrap();
        }
        for name in ["console", "com", "com0", "com12", "été 1.0"] {
            create(&places, &disk, name).unwrap();
        }
    }
}
