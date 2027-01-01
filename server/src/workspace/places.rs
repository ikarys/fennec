//! The places folders can be picked in: the home, and the disks of Windows under WSL. Nothing else of the machine.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::iter;
use std::path::{Path, PathBuf};

use crate::error::{ApiError, Result};

/// The places of this machine. Every folder the user names goes through [`Places::enter`].
#[derive(Debug)]
pub struct Places {
    /// The home of the user.
    home: PathBuf,
    /// The disks of Windows, like `/mnt/c`.
    disks: Vec<PathBuf>,
}

impl Places {
    /// This home, and the disks that are there.
    pub fn new(home: &Path, disks: Vec<PathBuf>) -> Result<Self> {
        let there = |disk: PathBuf| disk.canonicalize().ok();
        Ok(Self {
            home: real(home)?,
            disks: disks.into_iter().filter_map(there).collect(),
        })
    }

    /// The home of the user.
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Each place, with the name the user knows it by.
    pub fn named(&self) -> impl Iterator<Item = (String, &Path)> {
        let disk = |disk: &PathBuf| {
            let letter = disk.file_name().unwrap_or_default().to_string_lossy();
            format!("{}:", letter.to_uppercase())
        };
        iter::once(("Home".into(), self.home()))
            .chain(self.disks.iter().map(move |at| (disk(at), at.as_path())))
    }

    /// The place a folder is in, or is. Only for a path without links nor `..`: they could lead elsewhere.
    pub fn holding(&self, folder: &Path) -> Option<&Path> {
        self.named()
            .map(|(_, place)| place)
            .find(|place| folder.starts_with(place))
    }

    /// Whether a folder is on a disk of Windows, which has its own rules for names.
    pub fn is_on_disk(&self, folder: &Path) -> bool {
        self.holding(folder)
            .is_some_and(|place| place != self.home())
    }

    /// Where a path really leads, refused in the words of `refusal` when that is in none of the places.
    pub fn enter(&self, path: &Path, refusal: &str) -> Result<PathBuf> {
        let folder = real(path)?;
        let place = self
            .holding(&folder)
            .ok_or_else(|| ApiError::invalid(refusal))?;
        Ok(if self.is_on_disk(&folder) {
            spelled(place, &folder)
        } else {
            folder
        })
    }

    /// Where the user can choose, in words.
    pub fn told(&self) -> &'static str {
        if self.disks.is_empty() {
            "inside your home directory"
        } else {
            "inside your home directory or on a disk of Windows"
        }
    }
}

/// A path without links nor `..`.
fn real(path: &Path) -> Result<PathBuf> {
    path.canonicalize()
        .map_err(|_| ApiError::invalid("This folder does not exist or cannot be read"))
}

/// A folder of a disk as the disk writes it. Windows takes `users` for `Users`: without this, one folder would be two
/// projects.
fn spelled(disk: &Path, folder: &Path) -> PathBuf {
    let inside = folder.strip_prefix(disk).unwrap_or(Path::new(""));
    inside.iter().fold(disk.to_path_buf(), |at, name| {
        let entries = fs::read_dir(&at).into_iter().flatten().flatten();
        let names: Vec<OsString> = entries.map(|entry| entry.file_name()).collect();
        let lower = |name: &std::ffi::OsStr| name.to_string_lossy().to_lowercase();
        let other = names.iter().find(|one| lower(one) == lower(name));
        // A folder can be told to tell them apart: the exact name comes first.
        let other = other.filter(|_| !names.iter().any(|one| one == name));
        at.join(other.map_or(name, OsString::as_os_str))
    })
}

/// The disks of Windows that are mounted now, none out of WSL. Asked each time: they can come after Fennec started.
pub fn disks() -> Vec<PathBuf> {
    let read = |path| fs::read_to_string(path).unwrap_or_default();
    let kernel = read("/proc/sys/kernel/osrelease").to_lowercase();
    if kernel.contains("microsoft") {
        mounted(&read("/proc/self/mounts"))
    } else {
        Vec::new()
    }
}

/// The disks of Windows in a table of mounts: `/mnt/` and one letter, and really one of Windows.
fn mounted(table: &str) -> Vec<PathBuf> {
    let mut found = BTreeMap::new();
    for line in table.lines() {
        let mut parts = line.split(' ').skip(1);
        let (Some(at), Some(kind), Some(options)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if !matches!(at.strip_prefix("/mnt/").map(str::as_bytes), Some([letter]) if letter.is_ascii_lowercase())
        {
            continue;
        }
        let windows = match kind {
            "drvfs" | "virtiofs" => true,
            "9p" => options.contains("aname=drvfs"),
            _ => false,
        };
        // The last one mounted hides the others.
        found.insert(at, windows);
    }
    found.retain(|_, windows| *windows);
    found.into_keys().map(PathBuf::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_disks_of_windows_are_found_in_the_mounts() {
        let drive = "rw,noatime,aname=drvfs;path=C:\\;uid=1000,cache=0x5 0 0";
        let table = format!(
            "/dev/sdd / ext4 rw 0 0\n\
             none /mnt/wsl tmpfs rw 0 0\n\
             none /mnt/wslg tmpfs rw 0 0\n\
             C:\\134 /mnt/c 9p {drive}\n\
             drvfsaD /mnt/d virtiofs rw 0 0\n\
             E: /mnt/e drvfs rw 0 0\n\
             /dev/sde /mnt/f ext4 rw 0 0\n\
             server /mnt/g 9p rw,aname=/srv 0 0\n\
             C:\\134 /mnt/h 9p {drive}\n\
             none /mnt/h tmpfs rw 0 0\n\
             C:\\134 /mnt/c/inside 9p {drive}\n\
             C:\\134 /mnt/I 9p {drive}\n\
             C:\\134 /mnt/cc 9p {drive}\n\
             C:\\134 /media/c 9p {drive}\n\
             broken"
        );
        let found = ["/mnt/c", "/mnt/d", "/mnt/e"].map(PathBuf::from);
        assert_eq!(mounted(&table), found);
        assert!(mounted("").is_empty());
    }

    #[test]
    fn a_folder_of_a_disk_has_one_spelling() {
        let dir = tempfile::tempdir().unwrap();
        let disk = dir.path();
        fs::create_dir_all(disk.join("Users/Tony")).unwrap();
        fs::create_dir_all(disk.join("twins")).unwrap();
        fs::create_dir_all(disk.join("Twins")).unwrap();
        for (typed, kept) in [
            ("users/TONY", "Users/Tony"),
            ("Users/Tony", "Users/Tony"),
            ("users/gone", "Users/gone"),
            ("twins", "twins"),
            ("Twins", "Twins"),
            ("", ""),
        ] {
            assert_eq!(spelled(disk, &disk.join(typed)), disk.join(kept), "{typed}");
        }
    }

    #[test]
    fn a_disk_that_is_gone_is_no_place() {
        let dir = tempfile::tempdir().unwrap();
        let places = Places::new(dir.path(), vec![dir.path().join("gone")]).unwrap();
        assert_eq!(places.named().count(), 1);
        assert_eq!(places.told(), "inside your home directory");
    }
}
