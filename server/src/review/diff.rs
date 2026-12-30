//! One file, as lines to compare: what the agent started from, and what it made.

use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufReader, Read};
use std::path::Path;

use fennec_core::changes::{self, Change};

/// Files above this size are not compared line by line.
const MAX_TEXT: u64 = 2 * 1024 * 1024;

/// What `unified` says of a file without lines.
pub const BINARY: &str = "Binary file";

/// The unified diff of a file, `BINARY` when it has no lines to show.
pub fn unified(base: &Path, work: &Path, path: &str) -> String {
    match (text(&base.join(path)), text(&work.join(path))) {
        (Some(before), Some(after)) => changes::unified(path, &before, &after),
        _ => BINARY.into(),
    }
}

/// Fills in the counts and the stamp of a change.
pub fn measure(base: &Path, work: &Path, change: &mut Change) {
    if let (Some(before), Some(after)) = (
        text(&base.join(&change.path)),
        text(&work.join(&change.path)),
    ) {
        (change.added, change.removed) = changes::count(&before, &after);
    }
    change.stamp = stamp(&work.join(&change.path));
}

/// The lines of a file, or the target of a link. "" for a missing file, `None` when it has no lines, or too many.
pub fn text(path: &Path) -> Option<String> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Some(String::new());
    };
    if meta.is_symlink() {
        let target = fs::read_link(path).unwrap_or_default();
        return Some(format!("{}\n", target.display()));
    }
    if !meta.is_file() || meta.len() > MAX_TEXT {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let lines = !bytes.iter().take(8192).any(|byte| *byte == 0);
    lines.then(|| String::from_utf8_lossy(&bytes).into_owned())
}

/// A number that changes with the content of a file. Kept under 2^53: a JSON reader may hold it in a float.
pub fn stamp(path: &Path) -> u64 {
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
    fn links_and_binaries_are_read_for_what_they_are() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        std::os::unix::fs::symlink("nowhere", at("link")).unwrap();
        fs::write(at("bin"), b"a\0b").unwrap();
        fs::write(at("odd"), b"caf\xe9\n").unwrap();
        let read = |name: &str| text(&at(name));
        assert_eq!(read("link").as_deref(), Some("nowhere\n"));
        assert_eq!(read("missing").as_deref(), Some(""));
        assert_eq!(read("bin"), None);
        assert!(read("odd").unwrap().starts_with("caf"));
        assert_eq!(unified(dir.path(), dir.path(), "bin"), BINARY);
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
