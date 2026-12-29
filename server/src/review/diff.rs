//! The changes of one file, between what the agent started from and what it made.

use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufReader, Read};
use std::path::Path;

use fennec_core::changes::{self, Change};

/// Files above this size are not compared line by line.
const MAX_TEXT: u64 = 2 * 1024 * 1024;

/// What one version of a file is.
enum Content {
    /// Lines to compare; "" for a missing file.
    Text(String),
    /// Not lines, or too many of them.
    Opaque,
}

/// The unified diff of a file, "Binary file" when it has no lines to show.
pub fn unified(base: &Path, work: &Path, path: &str) -> String {
    match (read(&base.join(path)), read(&work.join(path))) {
        (Content::Text(before), Content::Text(after)) => changes::unified(path, &before, &after),
        _ => "Binary file".into(),
    }
}

/// Fills in the counts and the stamp of a change.
pub fn measure(base: &Path, work: &Path, change: &mut Change) {
    if let (Content::Text(before), Content::Text(after)) = (
        read(&base.join(&change.path)),
        read(&work.join(&change.path)),
    ) {
        (change.added, change.removed) = changes::count(&before, &after);
    }
    change.stamp = stamp(&work.join(&change.path));
}

/// Reads a file, or the target of a link.
fn read(path: &Path) -> Content {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Content::Text(String::new());
    };
    if meta.is_symlink() {
        let target = fs::read_link(path).unwrap_or_default();
        return Content::Text(format!("{}\n", target.display()));
    }
    if !meta.is_file() || meta.len() > MAX_TEXT {
        return Content::Opaque;
    }
    match fs::read(path) {
        Ok(bytes) if !bytes.iter().take(8192).any(|byte| *byte == 0) => {
            Content::Text(String::from_utf8_lossy(&bytes).into_owned())
        }
        _ => Content::Opaque,
    }
}

/// A number that changes with the content of a file. Kept under 2^53: a JSON reader may hold it in a float.
fn stamp(path: &Path) -> u64 {
    let mut hasher = DefaultHasher::new();
    fs::read_link(path).ok().hash(&mut hasher);
    if let Ok(file) = File::open(path) {
        let (mut reader, mut block) = (BufReader::new(file), [0; 8192]);
        while let Ok(length @ 1..) = reader.read(&mut block) {
            hasher.write(&block[..length]);
        }
    }
    hasher.finish() >> 11
}

#[cfg(test)]
mod tests {
    use super::*;
    use fennec_core::changes::ChangeKind;

    #[test]
    fn links_and_binaries_are_shown_for_what_they_are() {
        let dir = tempfile::tempdir().unwrap();
        let (base, work) = (dir.path().join("base"), dir.path().join("work"));
        fs::create_dir_all(&base).unwrap();
        fs::create_dir_all(&work).unwrap();
        std::os::unix::fs::symlink("old", base.join("link")).unwrap();
        std::os::unix::fs::symlink("new", work.join("link")).unwrap();
        assert!(unified(&base, &work, "link").ends_with("-old\n+new\n"));
        fs::write(work.join("bin"), b"a\0b").unwrap();
        assert_eq!(unified(&base, &work, "bin"), "Binary file");
        fs::write(work.join("odd"), b"caf\xe9\n").unwrap();
        assert!(unified(&base, &work, "odd").contains("+caf"));
    }

    #[test]
    fn a_stamp_follows_the_content() {
        let dir = tempfile::tempdir().unwrap();
        let measured = |text: &str| {
            fs::write(dir.path().join("a"), text).unwrap();
            let mut change = Change::new("a", ChangeKind::Added);
            measure(Path::new("/nowhere"), dir.path(), &mut change);
            change
        };
        let (one, two) = (measured("a\nb\n"), measured("a\nc\n"));
        assert_eq!((one.added, one.removed), (2, 0));
        assert!(one.stamp != two.stamp && one == measured("a\nb\n"));
    }
}
