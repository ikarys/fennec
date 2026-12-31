//! The files the agent had changed, kept at each message so that one can go back to it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use fennec_core::changes::{Change, ChangeKind};
use fennec_core::rewind::Kept;

use crate::workspace::copies::Copies;
use crate::workspace::tree;

impl Copies {
    /// Keeps the files that wait, as they are now. One that did not change since the last time takes no more room, and a
    /// large one is not kept.
    // ponytail: never cleaned before the conversation is removed. Drop what no message names if it grows too big.
    pub fn keep(&self, pending: &[Change]) -> io::Result<Kept> {
        let is_gone = |change: &&Change| change.kind == ChangeKind::Deleted;
        let (gone, written): (Vec<_>, Vec<_>) = pending.iter().partition(is_gone);
        let small = |change: &&Change| !tree::stays(&self.work().join(&change.path));
        let written: Vec<_> = written.into_iter().filter(small).collect();
        let gone = gone.into_iter().map(|change| change.path.clone()).collect();
        if written.is_empty() {
            let name = String::new();
            return Ok(Kept { name, gone });
        }
        let (history, work) = (self.history(), self.work());
        let last = last(&history);
        let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        // As wide as it gets: the order of the names is the order in time.
        let name = format!("{:032x}", since.unwrap_or_default().as_nanos());
        for Change { path, .. } in written {
            let (from, to) = (work.join(path), history.join(&name).join(path));
            let same = last.as_ref().map(|last| history.join(last).join(path));
            match same.filter(|same| tree::exists(same) && tree::same(same, &from)) {
                Some(same) => link(&same, &to)?,
                None => tree::copy_entry(&from, &to)?,
            }
        }
        Ok(Kept { name, gone })
    }

    /// Takes what another conversation kept. Nothing is written twice: a large file would be, once per message.
    pub(super) fn share_history(&self, other: &Self) -> io::Result<()> {
        let kept = tree::files(&other.history());
        let mut kept = kept.iter();
        kept.try_for_each(|(path, from)| link(from, &self.history().join(path)))
    }

    /// Where a file that waits is, as it was then: the user's when the agent had not changed it. `None` when it was gone.
    pub fn at(&self, kept: &Kept, path: &str) -> Option<PathBuf> {
        if kept.gone.iter().any(|gone| gone == path) {
            return None;
        }
        let then = self.history().join(&kept.name).join(path);
        let changed = !kept.name.is_empty() && tree::exists(&then);
        Some(if changed {
            then
        } else {
            self.base().join(path)
        })
    }

    /// Puts the agent's files back as they were: the user's, as they are now, with what it had changed then. Its large
    /// files are not kept: they stay as they are now, since nothing could bring them back.
    pub fn put_back(&self, kept: &Kept) -> io::Result<()> {
        let mut wanted = tree::files(&self.base());
        wanted.retain(|path, _| !kept.gone.contains(path));
        if !kept.name.is_empty() {
            let folder = self.history().join(&kept.name);
            if !folder.is_dir() {
                return Err(io::Error::other("the files of this message are gone"));
            }
            wanted.extend(tree::files(&folder));
        }
        let now = tree::files(&self.work()).into_iter();
        wanted.extend(now.filter(|(_, at)| tree::stays(at)));
        tree::bring(&wanted, &[&self.work()])
    }
}

/// The last thing kept.
fn last(history: &Path) -> Option<String> {
    let entries = fs::read_dir(history).ok()?.flatten();
    entries
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .max()
}

/// Names a kept file once more. What is kept is never written again, so sharing it is safe.
fn link(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::hard_link(from, to)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{MetadataExt, symlink};

    use super::*;

    /// Copies of a folder that holds `a` and `b`.
    fn made() -> (tempfile::TempDir, Copies) {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source");
        fs::create_dir(&source).unwrap();
        for name in ["a", "b"] {
            fs::write(source.join(name), "mine").unwrap();
        }
        let copies = Copies::new(dir.path().join("c"));
        copies.create(Some(&source)).unwrap();
        (dir, copies)
    }

    fn write(copies: &Copies, path: &str, text: &str) {
        let path = copies.work().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(copies: &Copies, path: &str) -> Option<String> {
        fs::read_to_string(copies.work().join(path)).ok()
    }

    #[test]
    fn the_files_come_back_as_they_were() {
        let (_dir, copies) = made();
        let start = copies.keep(&copies.pending()).unwrap();
        assert_eq!(start, Kept::default());
        write(&copies, "new/c", "1");
        fs::remove_file(copies.work().join("a")).unwrap();
        let then = copies.keep(&copies.pending()).unwrap();
        assert_eq!(then.gone, ["a"]);
        write(&copies, "new/c", "2");
        write(&copies, "a", "again");
        write(&copies, "d", "more");
        write(&copies, ".fennec/picture.png", "p");
        write(&copies, "node_modules/x", "x");
        copies.put_back(&then).unwrap();
        assert_eq!(
            ["a", "b", "new/c", "d"].map(|path| read(&copies, path)),
            [None, Some("mine".into()), Some("1".into()), None]
        );
        for path in [".fennec/picture.png", "node_modules/x"] {
            assert!(
                read(&copies, path).is_some(),
                "{path} is no change of the agent"
            );
        }
        copies.put_back(&start).unwrap();
        assert!(copies.pending().is_empty());
    }

    #[test]
    fn a_file_is_found_as_it_was() {
        let (_dir, copies) = made();
        write(&copies, "c", "1");
        fs::remove_file(copies.work().join("a")).unwrap();
        let then = copies.keep(&copies.pending()).unwrap();
        write(&copies, "c", "2");
        let read = |path: &str| fs::read_to_string(copies.at(&then, path)?).ok();
        assert_eq!(
            ["a", "b", "c", "d"].map(read),
            [None, Some("mine".into()), Some("1".into()), None]
        );
        assert_eq!(
            copies.at(&Kept::default(), "b"),
            Some(copies.base().join("b"))
        );
    }

    #[test]
    fn what_the_user_has_now_stays() {
        let (_dir, copies) = made();
        write(&copies, "c", "1");
        let then = copies.keep(&copies.pending()).unwrap();
        fs::write(copies.base().join("b"), "accepted since").unwrap();
        copies.put_back(&then).unwrap();
        assert_eq!(read(&copies, "b").unwrap(), "accepted since");
        assert_eq!(copies.pending().len(), 1);
    }

    #[test]
    fn what_did_not_change_is_kept_once() {
        let (_dir, copies) = made();
        write(&copies, "c", "1");
        write(&copies, "d", "1");
        copies.keep(&copies.pending()).unwrap();
        write(&copies, "d", "2");
        let last = copies.keep(&copies.pending()).unwrap();
        let names = |path| {
            let file = copies.history().join(&last.name).join(path);
            fs::metadata(file).unwrap().nlink()
        };
        assert_eq!((names("c"), names("d")), (2, 1));
    }

    #[test]
    fn a_large_file_is_not_kept_and_going_back_does_not_lose_it() {
        let (_dir, copies) = made();
        let start = copies.keep(&copies.pending()).unwrap();
        write(&copies, "c", "1");
        let film = fs::File::create(copies.work().join("film.bin")).unwrap();
        film.set_len(100_000_001).unwrap();
        let then = copies.keep(&copies.pending()).unwrap();
        let kept = tree::files(&copies.history().join(&then.name));
        assert_eq!(kept.into_keys().collect::<Vec<_>>(), ["c"]);
        for mark in [then, start] {
            copies.put_back(&mark).unwrap();
            assert!(tree::stays(&copies.work().join("film.bin")));
        }
        assert_eq!((read(&copies, "c"), copies.pending().len()), (None, 1));
    }

    #[test]
    fn nothing_is_written_through_a_link_left_by_the_agent() {
        let (dir, copies) = made();
        write(&copies, "sub/c", "1");
        let then = copies.keep(&copies.pending()).unwrap();
        let precious = dir.path().join("precious");
        fs::create_dir(&precious).unwrap();
        fs::remove_dir_all(copies.work().join("sub")).unwrap();
        symlink(&precious, copies.work().join("sub")).unwrap();
        copies.put_back(&then).unwrap();
        assert!(fs::read_dir(&precious).unwrap().next().is_none());
        assert_eq!(read(&copies, "sub/c").unwrap(), "1");
    }

    #[test]
    fn a_copy_can_go_back_too_and_follows_no_link() {
        let (dir, copies) = made();
        write(&copies, "c", "1");
        let then = copies.keep(&copies.pending()).unwrap();
        write(&copies, "c", "2");
        fs::create_dir(copies.engine().join("sessions")).unwrap();
        fs::write(copies.engine().join("sessions/s-1.jsonl"), "{}").unwrap();
        symlink(dir.path(), copies.engine().join("pictures")).unwrap();
        let other = Copies::new(dir.path().join("other"));
        other.create_from(&copies).unwrap();
        other.put_back(&then).unwrap();
        assert_eq!(
            (read(&other, "c"), read(&copies, "c")),
            (Some("1".into()), Some("2".into()))
        );
        assert!(other.engine().join("sessions/s-1.jsonl").is_file());
        assert!(other.engine().join("pictures").is_symlink());
    }

    #[test]
    fn a_copy_shares_the_past_and_outlives_it() {
        let (_dir, copies) = made();
        write(&copies, "sub/c", "1");
        copies.keep(&copies.pending()).unwrap();
        let then = copies.keep(&copies.pending()).unwrap();
        let dir = tempfile::tempdir_in(copies.history().parent().unwrap()).unwrap();
        let other = Copies::new(dir.path().join("other"));
        other.create_from(&copies).unwrap();
        let file = |copies: &Copies| copies.at(&then, "sub/c").unwrap();
        let number = |copies| fs::metadata(file(copies)).unwrap().ino();
        assert_eq!(number(&copies), number(&other));
        assert_eq!(fs::metadata(file(&other)).unwrap().nlink(), 4);
        // Neither one writes in what the other one keeps.
        write(&other, "sub/c", "2");
        other.keep(&other.pending()).unwrap();
        assert_eq!(fs::read_to_string(file(&copies)).unwrap(), "1");
        fs::remove_dir_all(copies.history()).unwrap();
        other.put_back(&then).unwrap();
        assert_eq!(read(&other, "sub/c").unwrap(), "1");
    }

    #[test]
    fn a_state_that_is_gone_changes_nothing() {
        let (_dir, copies) = made();
        write(&copies, "c", "1");
        let lost = Kept {
            name: "lost".into(),
            gone: Vec::new(),
        };
        assert!(copies.put_back(&lost).is_err());
        assert_eq!(read(&copies, "c").unwrap(), "1");
    }
}
