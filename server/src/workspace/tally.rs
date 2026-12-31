//! What folders take on the disk. A file can stand there under several names, in one session or in several.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// The bytes of some folders, each file once.
#[derive(Debug, Default)]
pub struct Tally {
    /// Those of the files that have one name.
    alone: u64,
    /// The files that have several, by device and number.
    shared: BTreeMap<(u64, u64), Shared>,
}

/// A file that has several names.
#[derive(Debug, Clone, Copy)]
struct Shared {
    /// What it takes.
    bytes: u64,
    /// How many of its names were met.
    met: u64,
    /// How many it has.
    names: u64,
}

impl Tally {
    /// Weighs a file, or a folder with all it holds. What cannot be read counts for nothing, a link is not followed.
    pub fn of(path: &Path) -> Self {
        let mut tally = Self::default();
        tally.weigh(path);
        tally
    }

    /// Adds what is at this path.
    fn weigh(&mut self, path: &Path) {
        let Ok(meta) = fs::symlink_metadata(path) else {
            return;
        };
        if meta.is_dir() {
            let entries = fs::read_dir(path).into_iter().flatten().flatten();
            entries.for_each(|entry| self.weigh(&entry.path()));
        } else if meta.nlink() > 1 {
            let file = Shared {
                bytes: meta.blocks() * 512,
                met: 1,
                names: meta.nlink(),
            };
            self.meet((meta.dev(), meta.ino()), file);
        } else {
            self.alone += meta.blocks() * 512;
        }
    }

    /// Counts names of a file that has several.
    fn meet(&mut self, id: (u64, u64), file: Shared) {
        let known = self.shared.entry(id).or_insert(Shared { met: 0, ..file });
        known.met += file.met;
    }

    /// Adds what was weighed elsewhere.
    pub fn add(&mut self, other: &Self) {
        self.alone += other.alone;
        for (id, file) in &other.shared {
            self.meet(*id, *file);
        }
    }

    /// The bytes on the disk.
    pub fn taken(&self) -> u64 {
        self.alone + self.shared.values().map(|file| file.bytes).sum::<u64>()
    }

    /// The bytes that deleting all of it gives back: a file that has another name elsewhere stays.
    pub fn freed(&self) -> u64 {
        let gone = self.shared.values().filter(|file| file.met >= file.names);
        self.alone + gone.map(|file| file.bytes).sum::<u64>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_counts_once_and_goes_with_its_last_name() {
        const SIZE: u64 = 1 << 20;
        let dir = tempfile::tempdir().unwrap();
        let [a, b] = ["a", "b"].map(|name| dir.path().join(name));
        for folder in [&a, &b] {
            fs::create_dir(folder).unwrap();
            fs::write(folder.join("own"), vec![1; SIZE as usize]).unwrap();
        }
        fs::write(a.join("one"), vec![1; SIZE as usize]).unwrap();
        fs::hard_link(a.join("one"), a.join("two")).unwrap();
        fs::hard_link(a.join("one"), b.join("three")).unwrap();
        std::os::unix::fs::symlink(&b, a.join("link")).unwrap();
        let near = |bytes: u64, sizes: u64| bytes.abs_diff(sizes * SIZE) < 64 * 1024;
        let (mut both, other) = (Tally::of(&a), Tally::of(&b));
        assert!(near(both.taken(), 2) && near(both.freed(), 1), "{both:?}");
        both.add(&other);
        assert!(near(both.taken(), 3) && near(both.freed(), 3), "{both:?}");
        assert_eq!(Tally::of(&dir.path().join("none")).taken(), 0);
    }
}
