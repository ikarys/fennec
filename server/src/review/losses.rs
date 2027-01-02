//! The deletions that nothing could give back: the user says yes to each of them, or the file stays.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

use fennec_core::changes::{Change, ChangeKind};

use crate::review::git::Repository;
use crate::workspace::copies::Copies;
use crate::workspace::tree::{copy_entry, exists, same};

/// Which of these changes delete what only the folder of the user holds: git has no such version of it, and the agent did
/// not move it elsewhere. An empty file is no loss.
pub fn of(
    folder: &Path,
    repo: Option<&Repository>,
    copies: &Copies,
    changes: &[Change],
) -> BTreeSet<String> {
    let deleted = changes
        .iter()
        .filter(|change| change.kind == ChangeKind::Deleted);
    let there = deleted.filter(|change| size(&folder.join(&change.path)) > Some(0));
    let mut lost: BTreeSet<String> = there.map(|change| change.path.clone()).collect();
    if lost.is_empty() {
        return lost;
    }
    if let Some(repo) = repo {
        let asked: Vec<String> = lost.iter().cloned().collect();
        let kept = repo.kept(&asked);
        lost.retain(|path| !kept.contains(path));
    }
    let mut made: BTreeMap<u64, Vec<&Change>> = BTreeMap::new();
    for change in changes
        .iter()
        .filter(|change| change.kind == ChangeKind::Added)
    {
        if let Some(size) = size(&copies.work().join(&change.path)) {
            made.entry(size).or_default().push(change);
        }
    }
    lost.retain(|path| {
        let own = folder.join(path);
        let alike = size(&own).and_then(|size| made.get(&size));
        !alike
            .into_iter()
            .flatten()
            .any(|change| same(&own, &copies.work().join(&change.path)))
    });
    lost
}

/// Puts back in the copy of the agent the files the user did not let go: nothing waits for them any more.
pub fn restore(copies: &Copies, paths: &[String]) -> io::Result<()> {
    paths
        .iter()
        .try_for_each(|path| copy_entry(&copies.base().join(path), &copies.work().join(path)))
}

/// What an entry weighs, `None` when it is not there.
fn size(path: &Path) -> Option<u64> {
    exists(path)
        .then(|| path.symlink_metadata().ok())
        .flatten()
        .map(|meta| meta.len())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::review::git::tests::git;

    #[test]
    fn only_what_nothing_else_holds_is_a_loss() {
        let dir = tempfile::tempdir().unwrap();
        let (folder, copies) = (dir.path().join("source"), Copies::new(dir.path().join("c")));
        fs::create_dir(&folder).unwrap();
        let names = ["kept", "edited", "own", "moved", "empty"];
        for name in names {
            let text = if name == "empty" { "" } else { name };
            fs::write(folder.join(name), text).unwrap();
        }
        git(&folder, &["init", "-q"]);
        git(&folder, &["config", "user.name", "Test"]);
        git(&folder, &["config", "user.email", "test@example.com"]);
        git(&folder, &["add", "kept", "edited"]);
        git(&folder, &["commit", "-qm", "x"]);
        fs::write(folder.join("edited"), "not committed").unwrap();
        copies.create(Some(&folder)).unwrap();
        for name in names {
            fs::remove_file(copies.work().join(name)).unwrap();
        }
        fs::write(copies.work().join("there"), "moved").unwrap();
        let changes = copies.pending();
        let repo = Repository::of(&folder).unwrap();
        let lost = |repo| of(&folder, repo, &copies, &changes);
        let set = |names: &[&str]| -> BTreeSet<String> {
            names.iter().copied().map(String::from).collect()
        };
        assert_eq!(lost(Some(&repo)), set(&["edited", "own"]));
        assert_eq!(lost(None), set(&["edited", "kept", "own"]), "no repository");
        fs::remove_file(folder.join("own")).unwrap();
        assert_eq!(lost(Some(&repo)), set(&["edited"]), "the user removed it");
        restore(&copies, &["edited".into()]).unwrap();
        let text = fs::read_to_string(copies.work().join("edited")).unwrap();
        assert_eq!(text, "not committed");
    }
}
