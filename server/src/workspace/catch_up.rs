//! Brings what the user changed in their folder into copies where changes of the agent wait.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use fennec_core::changes::ChangeKind;

use crate::error::{ApiError, Result};
use crate::review::diff;
use crate::workspace::copies::{Copies, THROWAWAY};
use crate::workspace::tree;

/// What stands before the lines of the user where nobody could tell which to keep.
const THEIRS: &str = "your folder";
/// What stands after those of the agent.
const OURS: &str = "this session";

/// What came of it, by path.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Caught {
    /// What the user changed since the copies were made.
    pub changed: Vec<String>,
    /// Changed on both sides: it holds both.
    pub merged: Vec<String>,
    /// The same, with lines that say two things: both are in the file, between marks.
    pub torn: Vec<String>,
    /// Changed on both sides, and it cannot hold both: the one of the agent still waits.
    pub kept: Vec<String>,
    /// Removed by the agent and changed by the user: it is back.
    pub back: Vec<String>,
}

/// What both versions of a file make.
enum Both {
    /// One that holds both.
    Merged(PathBuf),
    /// The same, with marks where they disagree.
    Torn(PathBuf),
    /// They are not made of lines.
    Apart,
}

impl Copies {
    /// Makes the agent's changes start from the folder of the user as it is now. Nothing of either is lost, and nothing
    /// moves when it fails on the way to know what to do.
    pub fn catch_up(&self, source: &Path) -> Result<Caught> {
        let (base, work) = (self.base(), self.work());
        let room = tempfile::Builder::new()
            .prefix(THROWAWAY)
            .tempdir_in(&self.root)?;
        let (before, mine) = (tree::files(&base), tree::files(&work));
        let (mut fresh, mut wanted) = (before.clone(), mine.clone());
        let mut caught = Caught::default();
        for change in tree::differences(&before, &tree::taken(source)) {
            let path = change.path;
            let (was, ours) = (before.get(&path), mine.get(&path));
            // Taken once: the user can write in it while this runs.
            let theirs = (change.kind != ChangeKind::Deleted)
                .then(|| {
                    let held = room.path().join("theirs").join(&path);
                    tree::copy_entry(&source.join(&path), &held).map(|()| held)
                })
                .transpose()?;
            let theirs = theirs.filter(|held| tree::exists(held));
            set(&mut fresh, &path, theirs.clone());
            if alike(was, ours) || alike(ours, theirs.as_ref()) {
                set(&mut wanted, &path, theirs);
            } else if let (Some(ours), Some(theirs)) = (ours, &theirs) {
                match merge(room.path(), &path, [ours, theirs], was)? {
                    Both::Merged(made) => {
                        set(&mut wanted, &path, Some(made));
                        caught.merged.push(path.clone());
                    }
                    Both::Torn(made) => {
                        set(&mut wanted, &path, Some(made));
                        caught.torn.push(path.clone());
                    }
                    Both::Apart => caught.kept.push(path.clone()),
                }
            } else if theirs.is_some() {
                set(&mut wanted, &path, theirs);
                caught.back.push(path.clone());
            } else {
                caught.kept.push(path.clone());
            }
            caught.changed.push(path);
        }
        if let Some(path) = [&fresh, &wanted].into_iter().find_map(under_a_file) {
            // Written anyway, it would go through a link of the agent, out of its copy.
            return Err(ApiError::busy(format!(
                "{path} is a file on one side and a folder on the other. Nothing moved: put these changes in place by hand."
            )));
        }
        // The copy of the agent first: cut here, the same again ends it.
        tree::bring(&wanted, &[&work])?;
        tree::bring(&fresh, &[&base])?;
        Ok(caught)
    }
}

/// Whether the user changed a waiting file in their folder, in a way `catch_up` can bring in.
pub fn is_behind(folder: &Path, copies: &Copies, path: &str) -> bool {
    let target = folder.join(path);
    let holds = |place: &Path| tree::same(&target, &place.join(path));
    !target.is_dir() && !tree::stays(&target) && !holds(&copies.base()) && !holds(&copies.work())
}

/// Whether a file still holds two versions of the same lines, between the marks of `catch_up`.
pub fn is_torn(file: &Path) -> bool {
    diff::text(file).is_some_and(|text| {
        let has = |mark: &str, name: &str| {
            let line = format!("{mark} {name}");
            text.lines().any(|own| own.trim_end() == line)
        };
        has("<<<<<<<", THEIRS) || has(">>>>>>>", OURS)
    })
}

/// Names what a folder holds at a path, or that it holds nothing there.
fn set(files: &mut BTreeMap<String, PathBuf>, path: &str, held: Option<PathBuf>) {
    match held {
        Some(held) => files.insert(path.into(), held),
        None => files.remove(path),
    };
}

/// Whether two entries are the same, or both missing.
fn alike(a: Option<&PathBuf>, b: Option<&PathBuf>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => tree::same(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// A file that would stand under another file, or under a link.
fn under_a_file(files: &BTreeMap<String, PathBuf>) -> Option<&str> {
    let mut paths = files.keys();
    let blocked = |path: &&String| {
        let cuts = path.match_indices('/');
        cuts.map(|(at, _)| &path[..at])
            .any(|above| files.contains_key(above))
    };
    paths.find(blocked).map(String::as_str)
}

/// Puts two versions of a file together, in `room`. `was` is what both started from, if anything.
fn merge(
    room: &Path,
    path: &str,
    [ours, theirs]: [&PathBuf; 2],
    was: Option<&PathBuf>,
) -> Result<Both> {
    let plain = |file: &Path| {
        fs::symlink_metadata(file).is_ok_and(|meta| meta.is_file()) && diff::text(file).is_some()
    };
    let none = room.join("none");
    fs::write(&none, "")?;
    // A link or a picture before it was text on both sides: as if it was new.
    let was = was.filter(|was| plain(was)).unwrap_or(&none);
    if !plain(ours) || !plain(theirs) {
        return Ok(Both::Apart);
    }
    // From a folder that is in no repository: git merges three files, and reads nothing else.
    let done = Command::new("git")
        .current_dir(room)
        .args(["-c", "merge.conflictStyle=merge", "merge-file", "-p"])
        .args(["-L", THEIRS, "-L", "before", "-L", OURS, "--"])
        .args([theirs, was, ours])
        .output()?;
    // How many places disagree, over that it is an error.
    let places = done.status.code().filter(|code| *code < 128);
    let Some(places) = places else {
        let why = String::from_utf8_lossy(&done.stderr);
        return Err(io::Error::other(format!("git could not merge {path}: {}", why.trim())).into());
    };
    let made = room.join("made").join(path);
    // With the rights the agent gave it.
    tree::copy_entry(ours, &made)?;
    let rights = fs::metadata(&made)?.permissions();
    tree::remove(&made)?;
    fs::write(&made, done.stdout)?;
    fs::set_permissions(&made, rights)?;
    Ok(if places == 0 {
        Both::Merged(made)
    } else {
        Both::Torn(made)
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    /// Ten lines, one of them changed.
    fn lines(at: usize, text: &str) -> String {
        let line = |n: usize| if n == at { text.into() } else { n.to_string() };
        (1..=10).map(|n| line(n) + "\n").collect()
    }

    /// A folder with files of all kinds, and its copies.
    struct Made {
        _dir: tempfile::TempDir,
        source: PathBuf,
        copies: Copies,
    }

    impl Made {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let source = dir.path().join("source");
            fs::create_dir_all(source.join("src")).unwrap();
            for name in ["both", "clash", "mine", "theirs", "gone", "lost", "src/a"] {
                fs::write(source.join(name), lines(0, "")).unwrap();
            }
            fs::write(source.join("picture"), "a\0b").unwrap();
            let copies = Copies::new(dir.path().join("c"));
            copies.create(Some(&source)).unwrap();
            Self {
                _dir: dir,
                source,
                copies,
            }
        }

        fn user(&self, path: &str, text: &str) {
            fs::write(self.source.join(path), text).unwrap();
        }

        fn agent(&self, path: &str, text: &str) {
            fs::write(self.copies.work().join(path), text).unwrap();
        }

        fn held(&self, path: &str) -> String {
            fs::read_to_string(self.copies.work().join(path)).unwrap()
        }

        fn pending(&self) -> Vec<(String, ChangeKind)> {
            let pending = self.copies.pending().into_iter();
            pending.map(|change| (change.path, change.kind)).collect()
        }
    }

    #[test]
    fn what_both_changed_holds_both_and_the_rest_follows_the_folder() {
        let made = Made::new();
        made.agent("both", &lines(1, "agent"));
        let rights = fs::Permissions::from_mode(0o755);
        fs::set_permissions(made.copies.work().join("both"), rights).unwrap();
        made.agent("mine", "agent\n");
        fs::remove_file(made.copies.work().join("gone")).unwrap();
        made.agent("picture", "agent\0");
        made.agent("lost", "agent\n");
        made.user("both", &lines(9, "user"));
        made.user("theirs", "user\n");
        made.user("new", "user\n");
        made.user("gone", "user\n");
        made.user("picture", "user\0");
        made.user(".env", "secret");
        fs::remove_file(made.source.join("lost")).unwrap();
        assert!(is_behind(&made.source, &made.copies, "both"));
        assert!(is_behind(&made.source, &made.copies, "lost"));
        assert!(!is_behind(&made.source, &made.copies, "mine"));
        let caught = made.copies.catch_up(&made.source).unwrap();
        assert_eq!(caught.merged, ["both"]);
        assert_eq!(caught.kept, ["lost", "picture"]);
        assert_eq!(caught.back, ["gone"]);
        assert!(caught.torn.is_empty());
        assert_eq!(caught.changed.len(), 6);
        let both = lines(1, "agent").replace("9\n", "user\n");
        assert_eq!(made.held("both"), both);
        let mode = fs::metadata(made.copies.work().join("both")).unwrap();
        assert_eq!(mode.permissions().mode() & 0o777, 0o755);
        for path in ["theirs", "new", "gone"] {
            assert_eq!(made.held(path), "user\n");
        }
        assert!(!made.copies.work().join(".env").exists());
        // What waits is what the agent made, and nothing of the user.
        let waits = [
            ("both", ChangeKind::Modified),
            ("lost", ChangeKind::Added),
            ("mine", ChangeKind::Modified),
            ("picture", ChangeKind::Modified),
        ];
        assert_eq!(
            made.pending(),
            waits.map(|(path, kind)| (path.into(), kind))
        );
        assert!(!is_behind(&made.source, &made.copies, "both"));
        assert_eq!(
            made.copies.catch_up(&made.source).unwrap(),
            Caught::default()
        );
        let left = fs::read_dir(made.copies.work().parent().unwrap()).unwrap();
        let left = left.flatten().map(|entry| entry.file_name());
        assert!(
            !left
                .into_iter()
                .any(|name| name.to_string_lossy().starts_with(THROWAWAY))
        );
    }

    #[test]
    fn lines_that_say_two_things_are_both_kept_between_marks() {
        let made = Made::new();
        made.agent("clash", &lines(5, "agent"));
        made.user("clash", &lines(5, "user"));
        assert!(!is_torn(&made.copies.work().join("clash")));
        let caught = made.copies.catch_up(&made.source).unwrap();
        assert_eq!(caught.torn, ["clash"]);
        let clash = made.held("clash");
        assert!(
            clash.contains(
                "4\n<<<<<<< your folder\nuser\n=======\nagent\n>>>>>>> this session\n6\n"
            ),
            "{clash}"
        );
        assert!(is_torn(&made.copies.work().join("clash")));
        // Another mark, in a text about git, is not ours.
        made.agent("mine", "<<<<<<< HEAD\n");
        assert!(!is_torn(&made.copies.work().join("mine")));
    }

    #[test]
    fn nothing_is_written_through_a_link_of_the_agent() {
        let made = Made::new();
        let outside = made.source.with_file_name("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("a"), "safe").unwrap();
        fs::write(outside.join("file"), "safe").unwrap();
        // A file that became a link: the link waits, and what it leads to is not read.
        let work = made.copies.work();
        fs::remove_file(work.join("both")).unwrap();
        symlink(outside.join("file"), work.join("both")).unwrap();
        made.user("both", "user\n");
        let caught = made.copies.catch_up(&made.source).unwrap();
        assert_eq!(caught.kept, ["both"]);
        assert!(work.join("both").is_symlink());
        // A folder that became one: what the user wrote under it has no place.
        fs::remove_dir_all(work.join("src")).unwrap();
        symlink(&outside, work.join("src")).unwrap();
        made.user("src/a", "user\n");
        made.user("theirs", "user\n");
        let refused = made.copies.catch_up(&made.source).unwrap_err();
        assert!(refused.message.starts_with("src/a is a file on one side"));
        assert_eq!(made.held("theirs"), lines(0, ""), "nothing moved");
        for name in ["a", "file"] {
            assert_eq!(fs::read_to_string(outside.join(name)).unwrap(), "safe");
        }
    }
}
