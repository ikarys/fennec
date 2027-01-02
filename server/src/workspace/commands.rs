//! The commands the user keeps in files: the ones of a project, and their own.
//!
//! They are where other agents look for them, so that one file serves them all.

use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use fennec_core::command::{self, Command, Scope, Words};
use fennec_core::shortcut::Shortcut;
use fennec_core::view::commands::{REMEMBER, is_own};
use serde::Deserialize;

use crate::error::{ApiError, Result};
use crate::preview::pages;
use crate::workspace::guide::{MOST, start_of};
use crate::workspace::skills;

/// Where they are, from the folder of the project or from the home.
const FOLDER: &str = ".claude/commands";
/// Ending of their files.
const ENDING: &str = "md";

/// A command to keep.
#[derive(Debug, Deserialize)]
pub struct NewCommand {
    /// The name it is called by.
    pub name: String,
    /// What it does, "" to let its first line say it.
    pub what: String,
    /// The prompt.
    pub text: String,
    /// Where it can be called.
    pub scope: Scope,
}

/// Every command that can be called from a project. The one of the project wins over the user's of the same name.
pub fn known(home: &Path, project: Option<&Path>) -> Vec<Command> {
    let mut known = project.map_or_else(Vec::new, |root| read(root, Scope::Project));
    for command in read(home, Scope::User) {
        if known.iter().all(|other| other.name != command.name) {
            known.push(command);
        }
    }
    known
}

/// What follows `/remember`, which is not for the model. `None` for anything else, a command of the user with this name too.
pub fn to_remember<'a>(home: &Path, project: Option<&str>, typed: &'a str) -> Option<&'a str> {
    command::called(typed).filter(|name| *name == REMEMBER)?;
    let theirs = known(home, project.map(Path::new));
    let fact = typed.trim_start().get(REMEMBER.len() + 1..)?;
    theirs
        .iter()
        .all(|one| one.name != REMEMBER)
        .then_some(fact)
}

/// What the user said, a command replaced by its prompt. What names none stays as it is: a path starts the same way. What
/// goes elsewhere than to an agent is refused: where it can go, it was sent already.
pub fn words(home: &Path, project: Option<impl AsRef<Path>>, typed: &str) -> Result<Words> {
    if let Some((goes, _)) = Shortcut::of(typed) {
        let message = format!(
            "#{} works in a session that is open, sent as a message",
            goes.name()
        );
        return Err(ApiError::invalid(message));
    }
    let Some(name) = command::called(typed) else {
        return Ok(typed.into());
    };
    let project = project.as_ref().map(AsRef::as_ref);
    let known = known(home, project);
    if let Some(command) = known.iter().find(|command| command.name == name) {
        return Ok(command.fill(typed));
    }
    let skills = skills::known(home, project);
    if let Some(found) = skills.iter().find(|found| found.skill.name == name) {
        return Ok(found.skill.fill(typed));
    }
    if name == REMEMBER {
        let message =
            "/remember works in a session: send a first message, or write it in Settings > Memory";
        return Err(ApiError::invalid(message));
    }
    if is_own(name) {
        let message = format!("/{name} is for the page: pick it in the list");
        return Err(ApiError::invalid(message));
    }
    // Alone, it can only be a command: the agent would not know what to do with it.
    if command::is_name(name) && typed.trim().len() == name.len() + 1 {
        return Err(ApiError::invalid(format!("There is no command /{name}")));
    }
    Ok(typed.into())
}

/// Writes a command. Never over another one.
pub fn keep(home: &Path, project: Option<&Path>, new: &NewCommand) -> Result<()> {
    let NewCommand {
        name, what, text, ..
    } = new;
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    if !command::is_name(name) || !name.chars().all(plain) {
        return Err(ApiError::invalid(
            "A name has lowercase letters, digits and dashes only",
        ));
    }
    let file = Command::file(what, text);
    if text.trim().is_empty() {
        return Err(ApiError::invalid("Write the prompt first"));
    }
    if file.len() > MOST {
        return Err(ApiError::invalid("This prompt is too long: 32 KB at most"));
    }
    let taken = || ApiError::busy(format!("/{name} exists already"));
    if is_own(name) || known(home, project).iter().any(|one| one.name == *name) {
        return Err(taken());
    }
    let folder = match new.scope {
        Scope::User => home.join(FOLDER),
        Scope::Project => inside(project.ok_or_else(|| {
            ApiError::invalid("This session has no folder: keep it for all your projects")
        })?)?,
    };
    fs::create_dir_all(&folder)?;
    let made = File::create_new(folder.join(name).with_extension(ENDING));
    let mut made = made.map_err(|error| match error.kind() {
        ErrorKind::AlreadyExists => taken(),
        _ => error.into(),
    })?;
    Ok(made.write_all(file.as_bytes())?)
}

/// The commands of a folder, by name.
fn read(root: &Path, scope: Scope) -> Vec<Command> {
    let entries = fs::read_dir(root.join(FOLDER)).into_iter().flatten();
    let files = entries.flatten().map(|entry| entry.path());
    let mut found: Vec<Command> = files
        .filter(|path| path.extension().is_some_and(|ending| ending == ENDING))
        .filter_map(|path| {
            let shown = format!("{FOLDER}/{}", path.file_name()?.to_str()?);
            let (path, shown) = match scope {
                // A project may come from anyone: its links do not lead out of it.
                Scope::Project => (pages::find(root, &shown).ok()?, shown),
                Scope::User => (path.clone(), format!("~/{shown}")),
            };
            let name = Path::new(&shown).file_stem()?.to_str()?.to_owned();
            let (mut text, cut) = start_of(&path)?;
            if cut {
                text += "\n[… cut here: a command holds 32 KB at most …]";
            }
            Command::read(&name, &text, scope, shown)
        })
        .collect();
    found.sort_by(|one, other| one.name.cmp(&other.name));
    found
}

/// Where the commands of a project go. Refused when a link leads out of it.
fn inside(project: &Path) -> Result<PathBuf> {
    let root = project.canonicalize()?;
    let mut folder = root.clone();
    for part in Path::new(FOLDER) {
        folder.push(part);
        if folder.exists() {
            folder = folder.canonicalize()?;
        }
        if !folder.starts_with(&root) {
            return Err(ApiError::invalid(
                "The commands of this project are kept outside of it: nothing is written there",
            ));
        }
    }
    Ok(folder)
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
            fs::write(home.join(path), text).unwrap();
        }
        (dir, home, project)
    }

    /// A command to keep.
    fn new(name: &str, scope: Scope) -> NewCommand {
        NewCommand {
            name: name.into(),
            what: "Read a page".into(),
            text: "Read it.\n\n$ARGUMENTS".into(),
            scope,
        }
    }

    #[test]
    fn a_skill_is_called_by_its_name_after_the_commands() {
        let (_dir, home, _project) = made(&[(".claude/commands/fix.md", "Fix it.")]);
        for name in ["adr", "fix"] {
            let folder = home.join(".claude/skills").join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(
                folder.join("SKILL.md"),
                "---\ndescription: Record.\n---\nSteps.",
            )
            .unwrap();
        }
        let said = words(&home, None::<&Path>, "/adr the database").unwrap();
        assert_eq!(said.text, "/adr the database");
        let received = said.received();
        assert!(
            received.contains("/opt/skills/adr/SKILL.md") && received.ends_with("the database")
        );
        assert_eq!(
            words(&home, None::<&Path>, "/fix").unwrap().received(),
            "Fix it."
        );
    }

    #[test]
    fn the_command_of_the_project_wins() {
        let (_dir, home, project) = made(&[
            (".claude/commands/fix.md", "Mine."),
            (".claude/commands/ask.md", "Ask."),
            (".claude/commands/notes.txt", "Not one."),
            ("project/.claude/commands/fix.md", "Theirs."),
        ]);
        let found = known(&home, Some(&project));
        let found: Vec<(&str, &str)> = found
            .iter()
            .map(|one| (one.path.as_str(), one.text.as_str()))
            .collect();
        let expected = [
            (".claude/commands/fix.md", "Theirs."),
            ("~/.claude/commands/ask.md", "Ask."),
        ];
        assert_eq!(found, expected);
        assert_eq!(known(&home, None).len(), 2);
    }

    #[test]
    fn a_link_of_a_project_does_not_lead_out_of_it() {
        let (_dir, home, project) = made(&[("private.md", "Private.")]);
        let folders = [project.join(FOLDER), home.join(FOLDER)];
        for folder in folders {
            symlink(home.join("private.md"), folder.join("open.md")).unwrap();
        }
        assert_eq!(read(&project, Scope::Project), []);
        // The user links their own files as they like.
        assert_eq!(read(&home, Scope::User).len(), 1);
    }

    #[test]
    fn a_long_command_says_it_was_cut() {
        let long = "a".repeat(MOST + 1);
        let (_dir, home, _) = made(&[(".claude/commands/long.md", &long)]);
        assert!(known(&home, None)[0].text.ends_with("at most …]"));
    }

    #[test]
    fn only_a_known_name_is_replaced() {
        let (_dir, home, project) = made(&[(".claude/commands/fix.md", "Fix $ARGUMENTS now.")]);
        let words = |typed| words(&home, Some(&project), typed);
        assert_eq!(
            words("/fix the total").unwrap().received(),
            "Fix the total now."
        );
        for typed in ["fix it", "/etc/hosts", "/tmp is full", "/ alone", "/"] {
            assert_eq!(words(typed), Ok(typed.into()), "{typed}");
        }
        assert_eq!(
            words("/fxi").unwrap_err().message,
            "There is no command /fxi"
        );
        assert_eq!(words("/model qwen").unwrap_err().status, 400);
        assert_eq!(words("#task later").unwrap_err().status, 400);
        assert_eq!(words("# Title"), Ok("# Title".into()));
    }

    #[test]
    fn what_is_kept_can_be_called() {
        let (_dir, home, project) = made(&[]);
        for (name, scope) in [("page", Scope::Project), ("mine", Scope::User)] {
            keep(&home, Some(&project), &new(name, scope)).unwrap();
        }
        let found = known(&home, Some(&project));
        let scopes: Vec<Scope> = found.iter().map(|one| one.scope).collect();
        assert_eq!(scopes, [Scope::Project, Scope::User]);
        assert_eq!(found[0].what, "Read a page");
        assert_eq!(found[0].text, "Read it.\n\n$ARGUMENTS");
    }

    #[test]
    fn a_first_command_makes_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        keep(dir.path(), Some(dir.path()), &new("page", Scope::Project)).unwrap();
        assert_eq!(read(dir.path(), Scope::Project).len(), 1);
    }

    #[test]
    fn nothing_is_written_over_a_command() {
        let (_dir, home, project) = made(&[(".claude/commands/fix.md", "Mine.")]);
        for name in ["fix", "model", "new"] {
            for scope in [Scope::Project, Scope::User] {
                let refused = keep(&home, Some(&project), &new(name, scope)).unwrap_err();
                assert_eq!(refused.message, format!("/{name} exists already"));
            }
        }
        // An empty file is no command, and still a file of the user.
        fs::write(home.join(FOLDER).join("empty.md"), "").unwrap();
        let refused = keep(&home, None, &new("empty", Scope::User)).unwrap_err();
        assert_eq!(refused.status, 409);
    }

    #[test]
    fn a_command_that_cannot_be_called_is_refused() {
        let (_dir, home, project) = made(&[]);
        for name in ["", "../up", "Page", "a_b", "-a", "a b", "é"] {
            assert!(
                keep(&home, Some(&project), &new(name, Scope::User)).is_err(),
                "{name}"
            );
        }
        for text in [" \n".to_owned(), "a".repeat(MOST)] {
            let new = NewCommand {
                text,
                ..new("page", Scope::User)
            };
            assert_eq!(keep(&home, None, &new).unwrap_err().status, 400);
        }
        assert!(keep(&home, None, &new("page", Scope::Project)).is_err());
        assert_eq!(known(&home, Some(&project)), []);
    }

    #[test]
    fn nothing_is_written_outside_of_the_project() {
        let (dir, home, _) = made(&[]);
        let (project, outside) = (home.join("linked"), dir.path().join("outside"));
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(&outside).unwrap();
        symlink(&outside, project.join(".claude")).unwrap();
        assert!(keep(&home, Some(&project), &new("page", Scope::Project)).is_err());
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    }
}
