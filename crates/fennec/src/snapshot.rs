//! Copies of files edited in place, so one edit can be undone: `<db dir>/snapshots/<session id>/<snapshot id>`.

use crate::domain::undo::Undo;
use std::path::{Path, PathBuf};

pub struct Snapshots {
    dir: PathBuf,
}

const MAX_SNAPSHOT_BYTES: u64 = 10 * 1024 * 1024;

impl Snapshots {
    pub fn new(db_path: &Path, session_id: &str) -> Snapshots {
        Snapshots {
            dir: root(db_path).join(session_id),
        }
    }

    /// Copies `path` before it is changed; a missing file records `existed: false` and copies nothing; a file over 10 MiB gives `Undo::TooLarge` and copies nothing.
    pub fn take(&self, path: &Path) -> std::io::Result<Undo> {
        let id = crate::domain::id::new_id();
        match std::fs::metadata(path) {
            Ok(metadata) => {
                if metadata.len() > MAX_SNAPSHOT_BYTES {
                    return Ok(Undo::TooLarge);
                }
                std::fs::create_dir_all(&self.dir)?;
                std::fs::copy(path, self.dir.join(&id))?;
                Ok(Undo::Available {
                    snapshot: id,
                    path: path.display().to_string(),
                    existed: true,
                })
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Undo::Available {
                snapshot: id,
                path: path.display().to_string(),
                existed: false,
            }),
            Err(error) => Err(error),
        }
    }

    /// Puts the file back as it was before that edit, or deletes it when the edit created it.
    pub fn restore(&self, undo: &Undo) -> std::io::Result<()> {
        let (snapshot, path, existed) = match undo {
            Undo::Available {
                snapshot,
                path,
                existed,
            } => (snapshot, path, *existed),
            Undo::TooLarge => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "this edit has no undo copy",
                ));
            }
        };
        if !is_fennec_id(snapshot) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid snapshot id",
            ));
        }
        let target = Path::new(path);
        if existed {
            std::fs::copy(self.dir.join(snapshot), target)?;
        } else {
            match std::fs::remove_file(target) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

/// Removes every snapshot of a session (a missing directory is fine).
pub fn delete_session(db_path: &Path, session_id: &str) -> std::io::Result<()> {
    if !is_fennec_id(session_id) {
        return Ok(());
    }
    let dir = root(db_path).join(session_id);
    match std::fs::remove_dir_all(&dir) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn root(db_path: &Path) -> PathBuf {
    db_path.parent().unwrap_or(Path::new(".")).join("snapshots")
}

fn is_fennec_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::test_support::temp_dir;

    #[test]
    fn restores_a_modified_file() {
        let dir = temp_dir();
        let db = dir.join("fennec.db");
        let file = dir.join("a.txt");
        std::fs::write(&file, "before").unwrap();
        let snapshots = Snapshots::new(&db, "s1");
        let undo = snapshots.take(&file).unwrap();
        std::fs::write(&file, "after").unwrap();
        snapshots.restore(&undo).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "before");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn deletes_a_created_file() {
        let dir = temp_dir();
        let db = dir.join("fennec.db");
        let file = dir.join("new.txt");
        let snapshots = Snapshots::new(&db, "s1");
        let undo = snapshots.take(&file).unwrap();
        assert!(matches!(undo, Undo::Available { existed: false, .. }));
        std::fs::write(&file, "created").unwrap();
        snapshots.restore(&undo).unwrap();
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_large_file_has_no_snapshot() {
        let dir = temp_dir();
        let db = dir.join("fennec.db");
        let file = dir.join("big.txt");
        std::fs::write(&file, vec![b'x'; MAX_SNAPSHOT_BYTES as usize + 1]).unwrap();
        let snapshots = Snapshots::new(&db, "s1");
        let undo = snapshots.take(&file).unwrap();
        assert_eq!(undo, Undo::TooLarge);
        let session_dir = root(&db).join("s1");
        assert!(!session_dir.exists() || std::fs::read_dir(&session_dir).unwrap().next().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_a_snapshot_id_with_a_path() {
        let dir = temp_dir();
        let db = dir.join("fennec.db");
        let file = dir.join("a.txt");
        std::fs::write(&file, "original").unwrap();
        let snapshots = Snapshots::new(&db, "s1");
        // A file where the traversal lands: only the id check keeps it out.
        std::fs::create_dir_all(dir.join("snapshots").join("s1")).unwrap();
        std::fs::write(dir.join("snapshots").join("x"), "planted").unwrap();
        let undo = Undo::Available {
            snapshot: "../x".to_string(),
            path: file.display().to_string(),
            existed: true,
        };
        assert!(snapshots.restore(&undo).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "original");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
