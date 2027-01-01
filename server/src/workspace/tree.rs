//! Copying and comparing folders. Links stay links; secrets and heavy folders are never copied, nor the large files of
//! the user.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, Metadata};
use std::io::{self, BufRead, BufReader};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use fennec_core::changes::{Change, ChangeKind};

use crate::workspace::names::{PICTURES, heavy, skipped};

/// Largest file taken from the user's folder or kept at each message, in bytes: over it, it is a model or a film, not
/// something to work on.
const LARGE: u64 = 100_000_000;

/// A file that is not copied around.
fn is_large(meta: &Metadata) -> bool {
    meta.is_file() && meta.len() > LARGE
}

/// Size of what `take_folder` would copy, in bytes.
pub fn measure(folder: &Path) -> u64 {
    weigh(folder, false)
}

/// Size of a folder without what stays there. A repository goes whole: it is broken without one of its files.
fn weigh(folder: &Path, whole: bool) -> u64 {
    let entries = children(folder).unwrap_or_default().into_iter();
    entries
        .filter(|(name, _)| !skipped(name))
        .map(|(name, path)| match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_dir() => weigh(&path, whole || name == ".git"),
            Ok(meta) if whole || !is_large(&meta) => meta.len(),
            _ => 0,
        })
        .sum()
}

/// The large files of the user's folder, by relative path: they are not copied.
pub fn large(source: &Path) -> Vec<String> {
    let mut found = files(source);
    found.retain(|path, at| !path.split('/').any(skipped) && stays(at));
    found.into_keys().collect()
}

/// Whether the file at this path is a large one.
pub fn stays(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| is_large(&meta))
}

/// Copies a file, a link or a folder over what is at `to`. A missing entry copies nothing.
pub fn copy_entry(from: &Path, to: &Path) -> io::Result<()> {
    copy(from, to, true)
}

/// Copies an entry, with its large files only when it goes `whole`.
fn copy(from: &Path, to: &Path, whole: bool) -> io::Result<()> {
    let Ok(meta) = fs::symlink_metadata(from) else {
        return Ok(());
    };
    if !whole && is_large(&meta) {
        return Ok(());
    }
    if meta.is_dir() {
        fs::create_dir_all(to)?;
        return children(from)?
            .into_iter()
            .filter(|(name, _)| !skipped(name))
            .try_for_each(|(name, path)| {
                let to = to.join(path.file_name().unwrap_or(name.as_ref()));
                copy(&path, &to, whole || name == ".git")
            });
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    if meta.is_symlink() {
        remove(to)?;
        std::os::unix::fs::symlink(fs::read_link(from)?, to)
    } else if meta.is_file() {
        // The time is kept: it tells what the agent made from what was already there.
        fs::copy(from, to)?;
        File::open(to)?.set_modified(meta.modified()?)
    } else {
        Ok(())
    }
}

/// Copies what a folder holds into another, with its repository only when asked.
pub fn copy_folder(from: &Path, to: &Path, with_git: bool) -> io::Result<()> {
    copy_inside(from, to, with_git, true)
}

/// Copies the user's folder as `copy_folder` does, without its large files.
pub fn take_folder(source: &Path, to: &Path, with_git: bool) -> io::Result<()> {
    copy_inside(source, to, with_git, false)
}

/// Copies what a folder holds, with its large files only when it goes `whole`.
fn copy_inside(from: &Path, to: &Path, with_git: bool, whole: bool) -> io::Result<()> {
    fs::create_dir_all(to)?;
    if !from.exists() {
        return Ok(());
    }
    children(from)?
        .into_iter()
        .filter(|(name, _)| !skipped(name) && (with_git || name != ".git"))
        .try_for_each(|(name, path)| {
            let to = to.join(path.file_name().unwrap_or(name.as_ref()));
            copy(&path, &to, whole || name == ".git")
        })
}

/// Entries of a folder with their name, in order.
fn children(folder: &Path) -> io::Result<BTreeMap<String, PathBuf>> {
    fs::read_dir(folder)?
        .map(|entry| {
            entry.map(|entry| {
                (
                    entry.file_name().to_string_lossy().into_owned(),
                    entry.path(),
                )
            })
        })
        .collect()
}

/// Removes a file or a link, if there is one.
pub fn remove(path: &Path) -> io::Result<()> {
    if exists(path) {
        fs::remove_file(path)
    } else {
        Ok(())
    }
}

/// Removes a folder with all it holds, whatever the rights its folders were left with. An app that is ending may still
/// write there: it is tried for as long as one is given to end.
pub fn erase(folder: &Path) -> io::Result<()> {
    let mut tries = 30;
    while let Err(error) = fs::remove_dir_all(folder) {
        if !exists(folder) {
            break;
        }
        tries -= 1;
        if tries == 0 {
            return Err(error);
        }
        // What cannot be opened makes the next try fail, with its own error.
        let _ = unseal(folder);
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

/// Lets the folders under this one, itself included, be read and emptied. Links are not followed.
fn unseal(folder: &Path) -> io::Result<()> {
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            unseal(&entry.path())?;
        }
    }
    Ok(())
}

/// Whether there is something at this path, a broken link included.
pub fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Every file and link under a folder, by relative path. A folder that cannot be read is left out.
pub fn files(root: &Path) -> BTreeMap<String, PathBuf> {
    let mut found = BTreeMap::new();
    gather(root, "", &mut found);
    found
}

/// Adds the files of one folder, then goes into its folders.
fn gather(folder: &Path, prefix: &str, found: &mut BTreeMap<String, PathBuf>) {
    for (name, path) in children(folder).unwrap_or_default() {
        if name == ".git" || name == PICTURES || (heavy(&name) && path.is_dir()) {
            continue;
        }
        let own = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if path.is_dir() && !path.is_symlink() {
            gather(&path, &own, found);
        } else {
            found.insert(own, path);
        }
    }
}

/// Whether two entries hold the same. Links compare by target.
pub fn same(a: &Path, b: &Path) -> bool {
    let (Ok(left), Ok(right)) = (fs::symlink_metadata(a), fs::symlink_metadata(b)) else {
        return exists(a) == exists(b);
    };
    if left.is_symlink() || right.is_symlink() {
        return left.is_symlink()
            && right.is_symlink()
            && fs::read_link(a).ok() == fs::read_link(b).ok();
    }
    if left.is_file() && right.is_file() {
        // One file under two names is not read: a large one takes long.
        if (left.dev(), left.ino()) == (right.dev(), right.ino()) {
            return true;
        }
        return left.len() == right.len() && same_bytes(a, b).unwrap_or(false);
    }
    left.is_file() == right.is_file()
}

/// Compares two files of the same size, a block at a time.
fn same_bytes(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (
        BufReader::new(File::open(a)?),
        BufReader::new(File::open(b)?),
    );
    loop {
        let (left, right) = (a.fill_buf()?, b.fill_buf()?);
        let length = left.len().min(right.len());
        if length == 0 {
            return Ok(left.len() == right.len());
        }
        if left[..length] != right[..length] {
            return Ok(false);
        }
        a.consume(length);
        b.consume(length);
    }
}

/// What changed between two folders, by path.
pub fn compare(base: &Path, work: &Path) -> Vec<Change> {
    differences(&files(base), &files(work))
}

/// What changed between two lists of files.
pub fn differences(
    base: &BTreeMap<String, PathBuf>,
    work: &BTreeMap<String, PathBuf>,
) -> Vec<Change> {
    let paths: BTreeSet<&String> = base.keys().chain(work.keys()).collect();
    let kind = |path: &String| match (base.get(path), work.get(path)) {
        (None, _) => Some(ChangeKind::Added),
        (_, None) => Some(ChangeKind::Deleted),
        (Some(before), Some(after)) => (!same(before, after)).then_some(ChangeKind::Modified),
    };
    paths
        .into_iter()
        .filter_map(|path| Some(Change::new(path.as_str(), kind(path)?)))
        .collect()
}

/// The files of the user's folder that go in the copies, by relative path.
pub fn taken(source: &Path) -> BTreeMap<String, PathBuf> {
    let mut fresh = files(source);
    fresh.retain(|path, at| !path.split('/').any(skipped) && !stays(at));
    fresh
}

/// Brings what changed in the user's folder into every copy; the first copy tells what it was. A file that became large
/// leaves the copies.
pub fn follow(source: &Path, copies: &[&Path]) -> io::Result<()> {
    bring(&taken(source), copies)
}

/// Makes every copy hold these files and no other; the first copy tells what they held.
pub fn bring(fresh: &BTreeMap<String, PathBuf>, copies: &[&Path]) -> io::Result<()> {
    let Some(first) = copies.first() else {
        return Ok(());
    };
    let changes = differences(&files(first), fresh);
    for copy in copies {
        // Remove first: a former link to a folder must be gone before anything is written under its name.
        for change in changes
            .iter()
            .filter(|change| change.kind != ChangeKind::Added)
        {
            remove(&copy.join(&change.path))?;
        }
        for (path, from) in changes
            .iter()
            .filter_map(|change| fresh.get_key_value(&change.path))
        {
            let to = copy.join(path);
            if to.is_dir() && !to.is_symlink() {
                fs::remove_dir_all(&to)?;
            }
            copy_entry(from, &to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fennec_core::changes::{Change, ChangeKind};
    use std::fs::File;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime};
    use tempfile::tempdir;

    /// Writes a file, creating its parent folders.
    fn write_file(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
    }

    /// Creates a symlink, replacing an existing entry at the link path.
    fn make_link(target: &str, link: &Path) {
        if let Some(parent) = link.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        if exists(link) {
            fs::remove_file(link).unwrap();
        }
        symlink(target, link).unwrap();
    }

    /// Sets the modification time of a file.
    fn set_mtime(path: &Path, time: SystemTime) {
        File::open(path).unwrap().set_modified(time).unwrap();
    }

    /// Returns the permission bits of a path on Unix.
    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    /// Writes the same starting entries into each of the given roots.
    fn seed_roots(roots: &[&Path]) {
        for root in roots {
            write_file(&root.join("keep.txt"), "same");
            write_file(&root.join("change.txt"), "old");
            write_file(&root.join("gone.txt"), "x");
            make_link("old", &root.join("link"));
        }
    }

    /// Measure counts files and links, but not folders nor skipped entries.
    #[test]
    fn measure_counts_files_and_symlinks_but_not_dirs_or_skipped() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        write_file(&root.join("a.txt"), "hello");
        write_file(&root.join("sub/b.txt"), "hi");
        make_link("a.txt", &root.join("link"));
        write_file(&root.join(".env"), "secret");
        write_file(&root.join("node_modules/pkg/index.js"), "x");
        write_file(&root.join("real/keep.txt"), "k");
        make_link("real", &root.join("dirlink"));
        assert_eq!(measure(root), 5 + 2 + 5 + 1 + 4);
    }

    /// Measure of a missing path or a file is zero.
    #[test]
    fn measure_missing_and_file_are_zero() {
        let dir = tempdir().unwrap();
        assert_eq!(measure(&dir.path().join("nope")), 0);
        let file = dir.path().join("file.txt");
        write_file(&file, "data");
        assert_eq!(measure(&file), 0);
    }

    /// Copying a file keeps its contents, permissions, and modification time.
    #[test]
    fn copy_entry_copies_file_with_permissions_and_mtime() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let from = root.join("src.txt");
        write_file(&from, "data");
        fs::set_permissions(&from, fs::Permissions::from_mode(0o640)).unwrap();
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        set_mtime(&from, time);
        let to = root.join("deep/dst.txt");
        copy_entry(&from, &to).unwrap();
        assert_eq!(fs::read_to_string(&to).unwrap(), "data");
        assert_eq!(mode(&to), 0o640);
        assert_eq!(fs::metadata(&to).unwrap().modified().unwrap(), time);
    }

    /// Copying a symlink keeps it a symlink and replaces a destination file.
    #[test]
    fn copy_entry_copies_symlink_and_replaces_destination() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let from = root.join("link");
        make_link("target.txt", &from);
        let to = root.join("deep/link");
        copy_entry(&from, &to).unwrap();
        assert!(to.is_symlink());
        assert_eq!(fs::read_link(&to).unwrap(), PathBuf::from("target.txt"));
        let dest = root.join("dest");
        write_file(&dest, "old");
        copy_entry(&from, &dest).unwrap();
        assert!(dest.is_symlink());
        assert_eq!(fs::read_link(&dest).unwrap(), PathBuf::from("target.txt"));
    }

    /// Copying a folder copies nested entries and skips skipped names inside it.
    #[test]
    fn copy_entry_copies_folder_skipping_skipped() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        write_file(&root.join("src/a.txt"), "a");
        write_file(&root.join("src/sub/b.txt"), "b");
        write_file(&root.join("src/node_modules/x.js"), "x");
        write_file(&root.join("src/.env"), "secret");
        let dst = root.join("dst");
        copy_entry(&root.join("src"), &dst).unwrap();
        assert_eq!(fs::read_to_string(dst.join("a.txt")).unwrap(), "a");
        assert_eq!(fs::read_to_string(dst.join("sub/b.txt")).unwrap(), "b");
        assert!(!exists(&dst.join("node_modules")));
        assert!(!exists(&dst.join(".env")));
    }

    /// Copying a missing entry is a no-op.
    #[test]
    fn copy_entry_missing_source_is_noop() {
        let dir = tempdir().unwrap();
        let dst = dir.path().join("dst");
        copy_entry(&dir.path().join("nope"), &dst).unwrap();
        assert!(!exists(&dst));
    }

    /// Copying a folder skips `.git` unless asked, and skips skipped names.
    #[test]
    fn copy_folder_skips_git_unless_asked() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        write_file(&root.join("src/a.txt"), "a");
        write_file(&root.join("src/.git/config"), "git");
        write_file(&root.join("src/.env"), "secret");
        let dst = root.join("dst");
        copy_folder(&root.join("src"), &dst, false).unwrap();
        assert_eq!(fs::read_to_string(dst.join("a.txt")).unwrap(), "a");
        assert!(!exists(&dst.join(".git")));
        assert!(!exists(&dst.join(".env")));
        let dst2 = root.join("dst2");
        copy_folder(&root.join("src"), &dst2, true).unwrap();
        assert_eq!(fs::read_to_string(dst2.join(".git/config")).unwrap(), "git");
    }

    /// Copying a missing folder still creates the destination.
    #[test]
    fn copy_folder_missing_source_creates_destination() {
        let dir = tempdir().unwrap();
        let dst = dir.path().join("dst");
        copy_folder(&dir.path().join("nope"), &dst, false).unwrap();
        assert!(dst.is_dir());
    }

    /// Files maps relative paths to files and symlinks only, never directories.
    #[test]
    fn files_collects_files_and_symlinks_only() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        write_file(&root.join("a.txt"), "a");
        write_file(&root.join("sub/b.txt"), "b");
        make_link("a.txt", &root.join("link"));
        make_link("missing", &root.join("broken"));
        fs::create_dir_all(root.join("empty")).unwrap();
        let found = files(root);
        assert_eq!(found["a.txt"].as_path(), root.join("a.txt").as_path());
        assert_eq!(
            found["sub/b.txt"].as_path(),
            root.join("sub/b.txt").as_path()
        );
        assert_eq!(found["link"].as_path(), root.join("link").as_path());
        assert_eq!(found["broken"].as_path(), root.join("broken").as_path());
        assert!(!found.contains_key("empty"));
        assert!(!found.contains_key("sub"));
    }

    /// Files skips `.git` and heavy folders, but keeps secret files.
    #[test]
    fn files_skips_git_and_heavy_but_keeps_secret_files() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        write_file(&root.join(".env"), "secret");
        write_file(&root.join(".git/config"), "git");
        write_file(&root.join("node_modules/pkg.js"), "x");
        write_file(&root.join("keep.txt"), "k");
        let found = files(root);
        assert!(found.contains_key(".env"));
        assert!(found.contains_key("keep.txt"));
        assert!(!found.contains_key(".git/config"));
        assert!(!found.contains_key("node_modules/pkg.js"));
        let other = tempdir().unwrap();
        write_file(&other.path().join(".git"), "file");
        assert!(files(other.path()).is_empty());
    }

    /// Files of a missing path or a file is empty.
    #[test]
    fn files_missing_and_file_roots_are_empty() {
        let dir = tempdir().unwrap();
        assert!(files(&dir.path().join("nope")).is_empty());
        let file = dir.path().join("file.txt");
        write_file(&file, "data");
        assert!(files(&file).is_empty());
    }

    /// Files uses lossy names for names that are not UTF-8.
    #[test]
    fn files_uses_lossy_names_for_non_utf8() {
        use std::os::unix::ffi::OsStrExt;
        let dir = tempdir().unwrap();
        let root = dir.path();
        let name = std::ffi::OsStr::from_bytes(b"bad\xff.txt");
        let path = root.join(name);
        fs::write(&path, "x").unwrap();
        let found = files(root);
        assert_eq!(found.get("bad\u{fffd}.txt"), Some(&path));
    }

    /// Files records a symlink to a folder without descending into it.
    #[test]
    fn files_records_symlink_to_dir_without_descending() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        write_file(&root.join("real/keep.txt"), "k");
        make_link("real", &root.join("linkdir"));
        let found = files(root);
        assert_eq!(found["linkdir"].as_path(), root.join("linkdir").as_path());
        assert_eq!(
            found["real/keep.txt"].as_path(),
            root.join("real/keep.txt").as_path()
        );
        assert!(!found.contains_key("linkdir/keep.txt"));
    }

    /// Same compares files by length first, then by bytes.
    #[test]
    fn same_compares_files_by_length_then_bytes() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let a = root.join("a.txt");
        let b = root.join("b.txt");
        let c = root.join("c.txt");
        let d = root.join("d.txt");
        write_file(&a, "hello");
        write_file(&b, "hello");
        write_file(&c, "hellx");
        write_file(&d, "hi");
        assert!(same(&a, &b));
        assert!(!same(&a, &c));
        assert!(!same(&a, &d));
        assert!(!same(&a, &root.join("missing")));
        let empty_a = root.join("empty-a");
        let empty_b = root.join("empty-b");
        write_file(&empty_a, "");
        write_file(&empty_b, "");
        assert!(same(&empty_a, &empty_b));
    }

    /// Same compares symlinks by target, not by what they point at.
    #[test]
    fn same_compares_symlinks_by_target() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let a = root.join("a");
        let b = root.join("b");
        let c = root.join("c");
        make_link("target", &a);
        make_link("target", &b);
        make_link("other", &c);
        assert!(same(&a, &b));
        assert!(!same(&a, &c));
        let file = root.join("file.txt");
        write_file(&file, "target");
        assert!(!same(&a, &file));
    }

    /// Same treats two non-file, non-symlink entries as equal.
    #[test]
    fn same_treats_other_entries_as_equal() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let first = root.join("first");
        let second = root.join("second");
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        assert!(same(&first, &second));
        assert!(same(&root.join("missing-a"), &root.join("missing-b")));
        let file = root.join("file.txt");
        write_file(&file, "x");
        assert!(!same(&first, &file));
    }

    /// Exists is true for a broken symlink and false for a missing path.
    #[test]
    fn exists_includes_broken_symlink() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let file = root.join("file.txt");
        write_file(&file, "x");
        assert!(exists(&file));
        assert!(exists(root));
        let broken = root.join("broken");
        make_link("missing", &broken);
        assert!(exists(&broken));
        assert!(!exists(&root.join("nope")));
    }

    /// Compare reports added, deleted, and modified entries sorted by path.
    #[test]
    fn compare_reports_added_deleted_modified_sorted() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let base = root.join("base");
        let work = root.join("work");
        write_file(&base.join("a.txt"), "old");
        write_file(&base.join("gone.txt"), "x");
        write_file(&base.join("same.txt"), "same");
        make_link("old", &base.join("link"));
        write_file(&work.join("a.txt"), "new");
        write_file(&work.join("added.txt"), "new");
        write_file(&work.join("same.txt"), "same");
        make_link("new", &work.join("link"));
        assert_eq!(
            compare(&base, &work),
            vec![
                Change::new("a.txt", ChangeKind::Modified),
                Change::new("added.txt", ChangeKind::Added),
                Change::new("gone.txt", ChangeKind::Deleted),
                Change::new("link", ChangeKind::Modified),
            ]
        );
    }

    /// Compare of identical folders is empty.
    #[test]
    fn compare_unchanged_is_empty() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let base = root.join("base");
        let work = root.join("work");
        seed_roots(&[&base, &work]);
        assert!(compare(&base, &work).is_empty());
    }

    /// Follow brings added, modified, deleted, and symlink changes into every copy.
    #[test]
    fn follow_brings_changes_into_every_copy() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let source = root.join("source");
        let base = root.join("base");
        let work = root.join("work");
        seed_roots(&[&source, &base, &work]);
        write_file(&source.join("change.txt"), "new");
        fs::remove_file(source.join("gone.txt")).unwrap();
        write_file(&source.join("added.txt"), "new");
        make_link("new", &source.join("link"));
        follow(&source, &[&base, &work]).unwrap();
        for copy in [&base, &work] {
            assert_eq!(fs::read_to_string(copy.join("change.txt")).unwrap(), "new");
            assert_eq!(fs::read_to_string(copy.join("added.txt")).unwrap(), "new");
            assert_eq!(fs::read_to_string(copy.join("keep.txt")).unwrap(), "same");
            assert!(!exists(&copy.join("gone.txt")));
            assert_eq!(
                fs::read_link(copy.join("link")).unwrap(),
                PathBuf::from("new")
            );
        }
    }

    /// Follow replaces a symlink to a folder with a real folder before writing under its name.
    #[test]
    fn follow_replaces_symlink_to_folder_with_folder() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let source = root.join("source");
        let base = root.join("base");
        let work = root.join("work");
        for copy in [&base, &work] {
            write_file(&copy.join("real/keep.txt"), "k");
            make_link("real", &copy.join("link"));
        }
        write_file(&source.join("link/inner.txt"), "inner");
        follow(&source, &[&base, &work]).unwrap();
        for copy in [&base, &work] {
            assert!(copy.join("link").is_dir());
            assert!(!copy.join("link").is_symlink());
            assert_eq!(
                fs::read_to_string(copy.join("link/inner.txt")).unwrap(),
                "inner"
            );
            assert!(!exists(&copy.join("real/keep.txt")));
        }
    }

    /// Follow skips skipped parts and leaves unchanged entries untouched.
    #[test]
    fn follow_skips_skipped_parts_and_keeps_unchanged() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let source = root.join("source");
        let base = root.join("base");
        let work = root.join("work");
        for copy in [&source, &base, &work] {
            write_file(&copy.join("keep.txt"), "same");
        }
        let old = SystemTime::UNIX_EPOCH + Duration::from_secs(100);
        let new = SystemTime::UNIX_EPOCH + Duration::from_secs(200);
        set_mtime(&base.join("keep.txt"), old);
        set_mtime(&work.join("keep.txt"), old);
        set_mtime(&source.join("keep.txt"), new);
        write_file(&source.join(".env"), "secret");
        follow(&source, &[&base, &work]).unwrap();
        assert!(!exists(&base.join(".env")));
        assert!(!exists(&work.join(".env")));
        assert_eq!(
            fs::metadata(base.join("keep.txt"))
                .unwrap()
                .modified()
                .unwrap(),
            old
        );
        assert_eq!(
            fs::metadata(work.join("keep.txt"))
                .unwrap()
                .modified()
                .unwrap(),
            old
        );
    }

    /// Follow with no copies is a no-op.
    #[test]
    fn follow_empty_copies_is_ok() {
        let dir = tempdir().unwrap();
        let source = dir.path().join("source");
        write_file(&source.join("a.txt"), "a");
        follow(&source, &[]).unwrap();
    }

    /// Follow with one copy updates that copy from the source.
    #[test]
    fn follow_single_copy_updates_base() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let source = root.join("source");
        let base = root.join("base");
        seed_roots(&[&source, &base]);
        write_file(&source.join("change.txt"), "new");
        follow(&source, &[&base]).unwrap();
        assert_eq!(fs::read_to_string(base.join("change.txt")).unwrap(), "new");
    }

    /// Follow replaces a file with a symlink.
    #[test]
    fn follow_replaces_file_with_symlink() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let source = root.join("source");
        let base = root.join("base");
        write_file(&base.join("entry"), "old");
        make_link("target", &source.join("entry"));
        follow(&source, &[&base]).unwrap();
        assert!(base.join("entry").is_symlink());
        assert_eq!(
            fs::read_link(base.join("entry")).unwrap(),
            PathBuf::from("target")
        );
    }
}
