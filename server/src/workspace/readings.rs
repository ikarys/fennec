//! What the user last read of the files that wait, and what they had read before: that is how one tells what is new.

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::workspace::copies::Copies;
use crate::workspace::tree;

impl Copies {
    /// Keeps the text the user reads of a file. `again`: what they had read of it stays beside.
    pub fn keep_reading(&self, path: &str, text: &str, again: bool) -> io::Result<()> {
        let (last, before) = (self.last_reading(path), self.reading_before(path));
        for folder in [last.parent(), before.parent()].into_iter().flatten() {
            fs::create_dir_all(folder)?;
        }
        tree::remove(&before)?;
        if again && last.exists() {
            fs::rename(&last, &before)?;
        }
        fs::write(last, text)
    }

    /// Where the text last read of a file is.
    fn last_reading(&self, path: &str) -> PathBuf {
        self.readings().join("last").join(path)
    }

    /// Where the text read before that one is.
    pub fn reading_before(&self, path: &str) -> PathBuf {
        self.readings().join("before").join(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_readings_are_kept_from_the_first_one_on() {
        let dir = tempfile::tempdir().unwrap();
        let copies = Copies::new(dir.path().into());
        let before = || fs::read_to_string(copies.reading_before("in/a")).ok();
        copies.keep_reading("in/a", "1", false).unwrap();
        assert_eq!(before(), None);
        copies.keep_reading("in/a", "2", true).unwrap();
        copies.keep_reading("in/a", "3", true).unwrap();
        assert_eq!(before().as_deref(), Some("2"));
        copies.keep_reading("in/a", "4", false).unwrap();
        assert_eq!(before(), None, "it waited no more in between");
    }
}
