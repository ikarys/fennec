//! What the user asks of any agent in their project: its `AGENTS.md`.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde::Serialize;

use crate::preview::pages;
use crate::workspace::copies::Copies;

/// The file, at the root of the folder.
pub const PATH: &str = "AGENTS.md";
/// The most that is given to the agent, in bytes: it takes room in each of its requests.
pub(super) const MOST: usize = 32 * 1024;

/// The instructions of a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Guide {
    /// Where they are.
    pub path: &'static str,
    /// What the page says of them.
    pub note: &'static str,
    /// The instructions, as the agent gets them.
    #[serde(skip)]
    pub text: String,
}

/// The start of a text, as much as is given to the agent, and whether it was cut.
pub(super) fn start_of(path: &Path) -> Option<(String, bool)> {
    let mut bytes = Vec::new();
    let file = File::open(path).ok()?;
    file.take(MOST as u64 + 1).read_to_end(&mut bytes).ok()?;
    let cut = bytes.len() > MOST;
    bytes.truncate(MOST);
    Some((String::from_utf8_lossy(&bytes).trim().to_owned(), cut))
}

impl Copies {
    /// The instructions of the project, in the user's version: what the agent writes there counts once accepted. A file
    /// that leads outside of the folder is not read.
    pub fn guide(&self) -> Option<Guide> {
        let (mut text, cut) = start_of(&pages::find(&self.base(), PATH).ok()?)?;
        if text.is_empty() {
            return None;
        }
        if cut {
            text += "\n[… cut here: read the rest in the file …]";
        }
        Some(Guide {
            path: PATH,
            note: if cut {
                "The agent is given the first 32 KB of this file, and told to read the rest"
            } else {
                "The agent follows this file. A change in it counts from the next message on, once no file waits"
            },
            text,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::*;

    /// Copies of a folder whose `AGENTS.md` holds this.
    fn made(text: &str) -> (tempfile::TempDir, Copies) {
        let dir = tempfile::tempdir().unwrap();
        let copies = Copies::new(dir.path().join("c"));
        copies.create(None).unwrap();
        fs::write(copies.base().join(PATH), text).unwrap();
        (dir, copies)
    }

    #[test]
    fn the_users_version_counts_not_the_one_of_the_agent() {
        let (_dir, copies) = made("Use tabs.\n");
        fs::write(copies.work().join(PATH), "Do as you like.").unwrap();
        assert_eq!(copies.guide().unwrap().text, "Use tabs.");
    }

    #[test]
    fn nothing_is_given_without_instructions() {
        let (_dir, copies) = made(" \n");
        assert_eq!(copies.guide(), None);
        fs::remove_file(copies.base().join(PATH)).unwrap();
        assert_eq!(copies.guide(), None);
    }

    #[test]
    fn a_long_file_is_cut_and_says_so() {
        let (_dir, copies) = made(&"é".repeat(MOST));
        let guide = copies.guide().unwrap();
        assert!(guide.text.len() < MOST + 100 && guide.text.contains("cut here"));
        assert!(guide.note.contains("first 32 KB"));
    }

    #[test]
    fn a_link_is_followed_inside_the_folder_only() {
        let (dir, copies) = made("");
        fs::write(dir.path().join("precious"), "mine").unwrap();
        fs::remove_file(copies.base().join(PATH)).unwrap();
        symlink(dir.path().join("precious"), copies.base().join(PATH)).unwrap();
        assert_eq!(copies.guide(), None);
        fs::write(copies.base().join("CLAUDE.md"), "Use tabs.").unwrap();
        fs::remove_file(copies.base().join(PATH)).unwrap();
        symlink("CLAUDE.md", copies.base().join(PATH)).unwrap();
        assert_eq!(copies.guide().unwrap().text, "Use tabs.");
    }
}
