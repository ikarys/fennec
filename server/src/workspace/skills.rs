//! The skills the agent may read: the ones of a project, and their own.
//!
//! They are where Claude Code looks for them, so that one folder serves them all.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use fennec_core::command::Scope;
use fennec_core::skill::Skill;

use crate::preview::pages;
use crate::workspace::guide::start_of;

/// Where they are, from the folder of the project or from the home.
const FOLDER: &str = ".claude/skills";

/// The file that makes a folder a skill.
const FILE: &str = "SKILL.md";

/// The most skills told to the agent: each one takes room in every request.
const MOST: usize = 100;

/// A skill and the folder it is in, here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// What the agent is told of it.
    pub skill: Skill,
    /// Where its folder is on the disk, the real one.
    pub folder: PathBuf,
    /// The agent is told of it. Otherwise it only reads it when the user calls it.
    pub on: bool,
}

impl Found {
    /// Where its folder is shown to the agent: here, then there.
    pub fn inside(&self) -> (PathBuf, String) {
        let there = format!("{}/{}", fennec_core::skill::ROOT, self.skill.name);
        (self.folder.clone(), there)
    }
}

/// Every skill that can be used from a project. The one of the project wins over the user's of the same name.
pub fn known(home: &Path, project: Option<&Path>) -> Vec<Found> {
    let mut found = project.map_or_else(Vec::new, |root| read(root, Scope::Project));
    for one in read(home, Scope::User) {
        if found.iter().all(|other| other.skill.name != one.skill.name) {
            found.push(one);
        }
    }
    found
}

/// Puts out the ones the user does not want told, and what is over the most there can be.
pub fn tell(found: &mut [Found], silenced: &BTreeSet<String>) {
    let mut left = MOST;
    for one in found {
        one.on = left > 0 && !silenced.contains(&one.skill.name);
        left -= usize::from(one.on);
    }
}

/// The skills of a project, or the user's own, with their folder.
pub fn of(home: &Path, project: Option<&Path>) -> Vec<Found> {
    project.map_or_else(
        || read(home, Scope::User),
        |project| read(project, Scope::Project),
    )
}

/// What a skill says, to be read by the user.
pub fn text(found: &Found) -> Option<String> {
    let (text, cut) = start_of(&found.folder.join(FILE))?;
    let mut text = fennec_core::skill::body(&text);
    if cut {
        text += "\n[… the rest is in the file …]";
    }
    Some(text)
}

/// The skills of a folder, by name.
fn read(root: &Path, scope: Scope) -> Vec<Found> {
    let entries = fs::read_dir(root.join(FOLDER)).into_iter().flatten();
    let mut found: Vec<Found> = entries
        .flatten()
        .filter_map(|entry| one(root, &entry.path(), scope))
        .collect();
    found.sort_by(|one, other| one.skill.name.cmp(&other.skill.name));
    found
}

/// One folder of skills, or `None` when it is not one the agent may be told of.
fn one(root: &Path, path: &Path, scope: Scope) -> Option<Found> {
    let name = path.file_name()?.to_str()?;
    let shown = format!("{FOLDER}/{name}/{FILE}");
    let folder = match scope {
        // A project may come from anyone: its links do not lead out of it.
        Scope::Project => {
            let real = pages::find(root, &shown).ok()?;
            let folder = real.parent()?.to_path_buf();
            let root = root.canonicalize().ok()?;
            if !folder.starts_with(root) {
                return None;
            }
            folder
        }
        // The user links their own folders as they like.
        Scope::User => {
            let folder = path.canonicalize().ok()?;
            if !folder.is_dir() {
                return None;
            }
            folder
        }
    };
    let shown = match scope {
        Scope::Project => shown,
        Scope::User => format!("~/{shown}"),
    };
    let (text, _) = start_of(&folder.join(FILE))?;
    let skill = Skill::read(name, &text, scope, shown)?;
    Some(Found {
        skill,
        folder,
        on: true,
    })
}

/// The skills the agent is told of.
pub fn told(skills: &[Found]) -> Vec<Skill> {
    let on = skills.iter().filter(|found| found.on);
    on.map(|found| found.skill.clone()).collect()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    /// A home and a project in it, with these files.
    fn made(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let project = home.join("project");
        for folder in [&home, &project] {
            fs::create_dir_all(folder.join(FOLDER)).unwrap();
        }
        for (path, text) in files {
            let file = home.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        (dir, home, project)
    }

    #[test]
    fn the_skill_of_the_project_wins_and_both_are_listed() {
        let (_dir, home, project) = made(&[
            (
                ".claude/skills/ask/SKILL.md",
                "---\ndescription: Ask.\n---\nDo it.",
            ),
            (
                ".claude/skills/fix/SKILL.md",
                "---\ndescription: Mine.\n---\nDo it.",
            ),
            (
                "project/.claude/skills/fix/SKILL.md",
                "---\ndescription: Theirs.\n---\nDo it.",
            ),
        ]);
        let found = known(&home, Some(&project));
        let found: Vec<(&str, &str, Scope)> = found
            .iter()
            .map(|one| {
                (
                    one.skill.name.as_str(),
                    one.skill.path.as_str(),
                    one.skill.scope,
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                ("fix", ".claude/skills/fix/SKILL.md", Scope::Project),
                ("ask", "~/.claude/skills/ask/SKILL.md", Scope::User),
            ]
        );
        assert_eq!(found[0].0, "fix");
        assert_eq!(known(&home, None).len(), 2);
    }

    #[test]
    fn a_silenced_skill_is_found_but_not_told_and_a_hundred_are_told_at_most() {
        let files: Vec<String> = (0..102)
            .map(|at| format!(".claude/skills/s{at:03}/SKILL.md"))
            .collect();
        let files: Vec<_> = files.iter().map(|path| (path.as_str(), "Do it.")).collect();
        let (_dir, home, _project) = made(&files);
        let mut found = known(&home, None);
        tell(&mut found, &BTreeSet::from(["s001".into()]));
        let off: Vec<_> = found.iter().filter(|one| !one.on).collect();
        let off: Vec<_> = off.iter().map(|one| one.skill.name.as_str()).collect();
        assert_eq!(off, ["s001", "s101"]);
        assert_eq!(text(&found[0]).as_deref(), Some("Do it."));
    }

    #[test]
    fn a_user_skill_may_be_a_link_to_a_folder_elsewhere() {
        let (dir, home, _project) = made(&[]);
        let outside = dir.path().join("elsewhere");
        fs::create_dir_all(outside.join("notes")).unwrap();
        fs::write(
            outside.join("notes/SKILL.md"),
            "---\ndescription: Take notes.\n---\nDo it.",
        )
        .unwrap();
        symlink(outside.join("notes"), home.join(FOLDER).join("notes")).unwrap();
        let found = known(&home, None);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].skill.what, "Take notes.");
        assert_eq!(found[0].folder, outside.join("notes"));
        assert_eq!(found[0].skill.path, "~/.claude/skills/notes/SKILL.md");
    }

    #[test]
    fn a_project_skill_linked_out_of_the_project_is_not_found() {
        let (dir, home, project) = made(&[]);
        let outside = dir.path().join("outside");
        fs::create_dir_all(outside.join("adr")).unwrap();
        fs::write(
            outside.join("adr/SKILL.md"),
            "---\ndescription: Record.\n---\nDo it.",
        )
        .unwrap();
        symlink(outside.join("adr"), project.join(FOLDER).join("adr")).unwrap();
        assert_eq!(known(&home, Some(&project)), []);
    }

    #[test]
    fn a_folder_without_a_skill_file_is_not_a_skill() {
        let (_dir, home, project) = made(&[
            (".claude/skills/ask/notes.md", "Not one."),
            ("project/.claude/skills/fix/README.md", "Not one."),
        ]);
        assert_eq!(known(&home, Some(&project)), []);
    }
}
