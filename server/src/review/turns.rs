//! One at a time in a folder of the user: two works that end together would write over each other, and git takes one
//! commit at a time.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::review::git::Repository;
use crate::store::lock;

/// Who puts files where.
#[derive(Debug, Default)]
pub struct Turns(Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>);

impl Turns {
    /// Does something in a folder once nobody else does in the same repository, or in this folder when it is in none.
    pub fn with<T>(&self, folder: &Path, act: impl FnOnce() -> T) -> T {
        let root = Repository::of(folder).and_then(|repo| repo.root());
        let turn = Arc::clone(
            lock(&self.0)
                .entry(root.unwrap_or_else(|| folder.into()))
                .or_default(),
        );
        let _mine = lock(&turn);
        act()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Duration;

    use super::*;
    use crate::review::git::tests::repository;

    #[test]
    fn two_folders_of_a_repository_take_turns_and_another_one_does_not_wait() {
        let (dir, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        repository(dir.path());
        let inside = dir.path().join("inside");
        std::fs::create_dir(&inside).unwrap();
        let (turns, (told, hears)) = (Turns::default(), channel());
        thread::scope(|scope| {
            turns.with(dir.path(), || {
                scope.spawn(|| turns.with(&inside, || told.send(()).unwrap()));
                assert_eq!(turns.with(other.path(), || 1), 1);
                assert!(hears.recv_timeout(Duration::from_millis(200)).is_err());
            });
            hears.recv_timeout(Duration::from_secs(10)).unwrap();
        });
    }
}
