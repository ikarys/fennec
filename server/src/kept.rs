//! Keeps one value of the user: in memory to answer, in a file to survive a restart.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::Result;
use crate::store::{lock, now, write};

/// A value and its file.
#[derive(Debug)]
pub struct Kept<T> {
    /// Where it is written.
    path: PathBuf,
    /// The value.
    value: Mutex<T>,
}

impl<T: Clone + Default + PartialEq + Serialize + DeserializeOwned> Kept<T> {
    /// Reads it. An unreadable file is put aside, never written over.
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let value = match fs::read(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => T::default(),
            read => match serde_json::from_slice(&read?) {
                Ok(value) => value,
                Err(_) => {
                    // One name each: a second one never takes the place of the first.
                    let name = format!("{}.unreadable", now());
                    fs::rename(&path, path.with_extension(name))?;
                    T::default()
                }
            },
        };
        Ok(Self {
            path,
            value: Mutex::new(value),
        })
    }

    /// A copy of it.
    pub fn read(&self) -> T {
        lock(&self.value).clone()
    }

    /// Changes it and writes it. A refused change leaves no trace.
    pub fn change<R>(&self, change: impl FnOnce(&mut T) -> Result<R>) -> Result<R> {
        let mut current = lock(&self.value);
        let mut next = current.clone();
        let given = change(&mut next)?;
        if next != *current {
            write(&self.path, &next)?;
            *current = next;
        }
        Ok(given)
    }
}

#[cfg(test)]
mod tests {
    use fennec_core::library::Library;

    use super::*;

    #[test]
    fn an_unreadable_file_is_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        fs::write(&path, "{").unwrap();
        let shelves = Kept::<Library>::open(path.clone()).unwrap();
        let add = |library: &mut Library| Ok(library.add_group("a", "UI")?);
        shelves.change(add).unwrap();
        assert!(shelves.change(add).is_err());
        assert_eq!(
            Kept::<Library>::open(path.clone())
                .unwrap()
                .read()
                .groups("a"),
            ["UI"]
        );
        fs::write(&path, "[").unwrap();
        Kept::<Library>::open(path).unwrap();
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
