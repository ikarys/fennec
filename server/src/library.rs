//! Keeps how the sessions are arranged: in memory to answer, `library.json` to survive a restart.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use fennec_core::library::Library;

use crate::error::Result;
use crate::fennec::Fennec;
use crate::store::{lock, now, write};

/// The arrangement and its file.
#[derive(Debug)]
pub struct Shelves {
    /// Where it is written.
    path: PathBuf,
    /// What it holds.
    library: Mutex<Library>,
}

impl Shelves {
    /// Reads the arrangement of a data folder. An unreadable one is put aside, never written over.
    pub fn open(data: &Path) -> io::Result<Self> {
        let path = data.join("library.json");
        let library = match fs::read(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Library::default(),
            read => match serde_json::from_slice(&read?) {
                Ok(library) => library,
                Err(_) => {
                    // One name each: a second one never takes the place of the first.
                    let name = format!("{}.unreadable", now());
                    fs::rename(&path, path.with_extension(name))?;
                    Library::default()
                }
            },
        };
        Ok(Self {
            path,
            library: Mutex::new(library),
        })
    }

    /// A copy of the arrangement.
    pub fn read(&self) -> Library {
        lock(&self.library).clone()
    }

    /// Changes the arrangement and writes it. A refused change leaves no trace.
    pub fn change(&self, change: impl FnOnce(&mut Library) -> Result<()>) -> Result<()> {
        let mut current = lock(&self.library);
        let mut next = current.clone();
        change(&mut next)?;
        if next != *current {
            write(&self.path, &next)?;
            *current = next;
        }
        Ok(())
    }
}

/// Puts a session in a group of its project, "" for none, and tells the pages.
pub fn file(app: &Fennec, session: &str, project: &str, group: &str) -> Result<()> {
    app.library
        .change(|library| Ok(library.file(session, project, group)?))?;
    app.store.events.arranged();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unreadable_arrangement_is_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("library.json"), "{").unwrap();
        let shelves = Shelves::open(dir.path()).unwrap();
        let add = |library: &mut Library| Ok(library.add_group("a", "UI")?);
        shelves.change(add).unwrap();
        assert!(shelves.change(add).is_err());
        assert_eq!(
            Shelves::open(dir.path()).unwrap().read().groups("a"),
            ["UI"]
        );
        fs::write(dir.path().join("library.json"), "[").unwrap();
        Shelves::open(dir.path()).unwrap();
        let aside = fs::read_dir(dir.path()).unwrap().flatten();
        let mut aside: Vec<_> = aside
            .filter(|file| {
                file.path()
                    .extension()
                    .is_some_and(|end| end == "unreadable")
            })
            .map(|file| fs::read_to_string(file.path()).unwrap())
            .collect();
        aside.sort();
        assert_eq!(aside, ["[", "{"]);
    }
}
