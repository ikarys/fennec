//! The private copies of one conversation: what the agent changes, and what it started from.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use fennec_core::changes::Change;

use crate::engine::engines::WAYS;
use crate::review::diff;
use crate::workspace::details::Details;
use crate::workspace::tally::Tally;
use crate::workspace::tree;

/// How the name of a copy made for one run starts. It stands beside `work`, so that it goes with the conversation.
pub const THROWAWAY: &str = "fennec-check-";

/// What the folder of a conversation takes on the disk, by kind.
#[derive(Debug, Default)]
pub struct Weight {
    /// The files as they were at each message.
    pub past: Tally,
    /// The copies of the user's folder.
    pub files: Tally,
    /// All of it.
    pub all: Tally,
}

/// The folder of a conversation.
#[derive(Debug, Clone)]
pub struct Copies {
    /// Where everything of this conversation is.
    pub(super) root: PathBuf,
}

impl Copies {
    /// The copies kept in this folder.
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Makes the copies of a folder of the user, or empty ones. Their large files stay where they are.
    pub fn create(&self, source: Option<&Path>) -> io::Result<()> {
        for folder in [self.work(), self.base(), self.engine(), self.replaced()] {
            fs::create_dir_all(folder)?;
        }
        let Some(source) = source else { return Ok(()) };
        tree::take_folder(source, &self.work(), true)?;
        // From the first copy: the folder of the user can be on a slow disk, and change meanwhile.
        tree::copy_folder(&self.work(), &self.base(), false)
    }

    /// What all of it takes on the disk.
    pub fn weigh(&self) -> Weight {
        let mut weight = Weight::default();
        for entry in fs::read_dir(&self.root).into_iter().flatten().flatten() {
            let path = entry.path();
            let tally = Tally::of(&path);
            weight.all.add(&tally);
            if path == self.history() {
                weight.past = tally;
            } else if path == self.work() || path == self.base() {
                weight.files.add(&tally);
            }
        }
        weight
    }

    /// Removes the copies made for one run that a cut left there.
    pub fn sweep(&self) -> io::Result<()> {
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with(THROWAWAY) {
                tree::erase(&entry.path())?;
            }
        }
        Ok(())
    }

    /// What the agent works in.
    pub fn work(&self) -> PathBuf {
        self.root.join("work")
    }

    /// The user's files, as they were when they were last read or accepted.
    pub fn base(&self) -> PathBuf {
        self.root.join("base")
    }

    /// The engine's own memory.
    pub fn engine(&self) -> PathBuf {
        self.root.join("engine")
    }

    /// The user's files that accepted ones took the place of.
    pub fn replaced(&self) -> PathBuf {
        self.root.join("replaced")
    }

    /// What changed in the files that went in the folder of the user.
    pub fn filed(&self) -> PathBuf {
        self.root.join("filed")
    }

    /// The files the agent had changed, as they were at each message.
    pub fn history(&self) -> PathBuf {
        self.root.join("history")
    }

    /// What the user read of the files that wait.
    pub fn readings(&self) -> PathBuf {
        self.root.join("readings")
    }

    /// What there is to see of each step.
    pub fn details(&self) -> Details {
        Details(self.root.join("steps"))
    }

    /// The files the agent changed, with their counts.
    pub fn pending(&self) -> Vec<Change> {
        let (base, work) = (self.base(), self.work());
        let mut changes = tree::compare(&base, &work);
        changes
            .iter_mut()
            .for_each(|change| diff::measure(&base, &work, change));
        changes
    }

    /// Brings in what the user changed in their folder, when no change of ours is waiting.
    pub fn refresh(&self, source: Option<&str>) -> io::Result<()> {
        let (base, work) = (self.base(), self.work());
        match source.map(Path::new).filter(|source| source.is_dir()) {
            Some(source) if tree::compare(&base, &work).is_empty() => {
                tree::follow(source, &[&base, &work])
            }
            _ => Ok(()),
        }
    }

    /// Makes the copies of another conversation, with all it can go back to. Nothing may run there meanwhile.
    pub fn create_from(&self, other: &Self) -> io::Result<()> {
        self.create(None)?;
        tree::copy_folder(&other.base(), &self.base(), false)?;
        tree::copy_folder(&other.work(), &self.work(), true)?;
        self.share_history(other)?;
        tree::copy_entry(&other.details().0, &self.details().0)?;
        // One by one: what the agent left in place of these folders, a link for one, is copied as it is, never followed.
        for part in fennec_engine::KEPT {
            tree::copy_entry(&other.engine().join(part), &self.engine().join(part))?;
        }
        // What the other engines keep, beside the folder of ours.
        for way in WAYS {
            let theirs = |copies: &Self| way.beside(&copies.engine()).folder().to_owned();
            tree::copy_entry(&theirs(other), &theirs(self))?;
        }
        Ok(())
    }

    /// Drops every change of the agent. The repository of the copy stays.
    pub fn reset(&self) -> io::Result<()> {
        let (work, git) = (self.work(), self.work().join(".git"));
        let aside = self.root.join(".git_saved");
        if tree::exists(&git) {
            if aside.exists() {
                fs::remove_dir_all(&aside)?;
            }
            fs::rename(&git, &aside)?;
        }
        if work.exists() {
            fs::remove_dir_all(&work)?;
        }
        tree::copy_folder(&self.base(), &work, false)?;
        if tree::exists(&aside) {
            fs::rename(&aside, &git)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(source: &Path) -> (tempfile::TempDir, Copies) {
        let dir = tempfile::tempdir().unwrap();
        let copies = Copies::new(dir.path().join("c"));
        copies.create(Some(source)).unwrap();
        (dir, copies)
    }

    fn source() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".git")).unwrap();
        fs::write(dir.path().join(".git/HEAD"), "ref").unwrap();
        fs::write(dir.path().join("a.txt"), "one\n").unwrap();
        dir
    }

    #[test]
    fn the_agent_gets_the_repository_and_nothing_is_pending() {
        let source = source();
        let (_dir, copies) = made(source.path());
        assert!(copies.work().join(".git/HEAD").exists() && !copies.base().join(".git").exists());
        assert!(copies.pending().is_empty());
    }

    #[test]
    fn a_reset_drops_the_changes_and_keeps_the_repository() {
        let source = source();
        let (_dir, copies) = made(source.path());
        fs::write(copies.work().join("a.txt"), "two\n").unwrap();
        fs::write(copies.work().join("b.txt"), "new\n").unwrap();
        let pending = copies.pending();
        assert_eq!(
            pending
                .iter()
                .map(|c| (c.added, c.removed))
                .collect::<Vec<_>>(),
            [(1, 1), (1, 0)]
        );
        copies.reset().unwrap();
        assert!(copies.pending().is_empty() && copies.work().join(".git/HEAD").exists());
        copies.reset().unwrap();
    }

    #[test]
    fn the_users_edits_come_in_only_when_nothing_waits() {
        let source = source();
        let (_dir, copies) = made(source.path());
        let path = source.path().to_str();
        fs::write(source.path().join("a.txt"), "mine\n").unwrap();
        fs::write(copies.work().join("b.txt"), "new\n").unwrap();
        copies.refresh(path).unwrap();
        assert_eq!(
            fs::read_to_string(copies.work().join("a.txt")).unwrap(),
            "one\n"
        );
        fs::remove_file(copies.work().join("b.txt")).unwrap();
        copies.refresh(path).unwrap();
        assert_eq!(
            fs::read_to_string(copies.work().join("a.txt")).unwrap(),
            "mine\n"
        );
        assert!(copies.pending().is_empty());
        copies.refresh(None).unwrap();
        copies.refresh(Some("/does/not/exist")).unwrap();
    }

    /// A file that is large, and takes no room.
    fn heavy(path: &Path) {
        let file = fs::File::create(path).unwrap();
        file.set_len(100_000_001).unwrap();
    }

    #[test]
    fn the_large_files_of_the_user_stay_in_their_folder() {
        let source = source();
        let large = source.path().join("model.bin");
        heavy(&large);
        heavy(&source.path().join(".git/pack"));
        assert!(tree::measure(source.path()) < 101_000_000);
        assert_eq!(tree::large(source.path()), ["model.bin"]);
        let (_dir, copies) = made(source.path());
        let held =
            |name: &str| copies.work().join(name).exists() || copies.base().join(name).exists();
        assert!(!held("model.bin"));
        assert!(
            copies.work().join(".git/pack").exists(),
            "a repository goes whole"
        );
        // Copies made before, or a file that grew: it leaves them, and is never seen as removed by the agent.
        for copy in [copies.work(), copies.base()] {
            heavy(&copy.join("model.bin"));
        }
        copies.refresh(source.path().to_str()).unwrap();
        assert!(!held("model.bin") && copies.pending().is_empty() && large.exists());
        // The one the agent makes is a change like any other.
        heavy(&copies.work().join("film.bin"));
        assert_eq!(copies.pending().len(), 1);
    }
}
