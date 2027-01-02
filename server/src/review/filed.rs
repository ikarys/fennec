//! What went in the folder of the user: what changed in it stays readable, and the last one can be taken back.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use fennec_core::changes::{Change, ChangeKind};
use fennec_core::conversation::{Conversation, Proposal, Role};
use fennec_core::filed::Filed;
use fennec_core::filing::Filing;
use fennec_core::text::plural;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::review::accept::{NO_FOLDER, leaves};
use crate::review::diff::{stamp, unified};
use crate::review::filing;
use crate::review::git::{Repository, without};
use crate::store::now;
use crate::workspace::copies::Copies;
use crate::workspace::folders;
use crate::workspace::tree::{copy_entry, exists, remove};

/// What changes in each of these files, before they go.
pub(super) fn differences(copies: &Copies, changes: &[&Change]) -> Vec<String> {
    let (base, work) = (copies.base(), copies.work());
    let read = |change: &&Change| unified(&base, &work, &change.path);
    changes.iter().map(read).collect()
}

/// Keeps them, in the order of the files: a path written by a model names nothing on the disk.
pub(super) fn keep(copies: &Copies, id: &str, differences: &[String]) -> io::Result<()> {
    let folder = copies.filed().join(id);
    fs::create_dir_all(&folder)?;
    for (at, text) in differences.iter().enumerate() {
        fs::write(folder.join(at.to_string()), text)?;
    }
    Ok(())
}

/// These files, as they are once in the folder.
pub(super) fn placed(folder: &Path, changes: &[&Change]) -> Vec<Change> {
    let seen = |change: &&Change| Change {
        stamp: stamp(&folder.join(&change.path)),
        ..(*change).clone()
    };
    changes.iter().map(seen).collect()
}

/// What changed in a file when it went.
pub fn difference(app: &Fennec, id: &str, filed: &str, path: &str) -> Result<String> {
    let c = app.store.get(id)?;
    let place = c.filed.iter().find(|one| one.id == filed).and_then(|one| {
        let at = one.changes.iter().position(|change| change.path == path)?;
        let folder = app.store.copies(id).filed().join(&one.id);
        Some(folder.join(at.to_string()))
    });
    place
        .and_then(|place| fs::read_to_string(place).ok())
        .ok_or_else(|| ApiError::missing("What changed there was not kept"))
}

/// Puts the folder back as it was before the last files went there. They wait again.
pub fn undo(app: &Fennec, id: &str, filed: &str) -> Result<()> {
    let c = app.store.get(id)?;
    let last = c.last_filed().filter(|last| last.id == filed).cloned();
    let last =
        last.ok_or_else(|| ApiError::busy("Only the last files that went can be taken back"))?;
    let _hold = app.store.hold(id, "Putting your files back")?;
    let folder = c.source.as_ref().map(PathBuf::from).ok_or(NO_FOLDER)?;
    app.turns
        .with(&folder, || put_back(app, &c, &folder, &last))
}

/// Puts back what these files replaced, where nobody else writes meanwhile. All of it, or nothing.
fn put_back(app: &Fennec, c: &Conversation, folder: &Path, last: &Filed) -> Result<()> {
    let copies = app.store.copies(&c.id);
    let replaced = copies.replaced().join(&last.id);
    for Change {
        path,
        kind,
        stamp: then,
        ..
    } in &last.changes
    {
        let target = folder.join(path);
        if stamp(&target) != *then || leaves(folder, &target) {
            return Err(ApiError::busy(format!(
                "You changed {path} since. Nothing moved: taking it back would lose what you wrote."
            )));
        }
        if *kind != ChangeKind::Added && !exists(&replaced.join(path)) {
            return Err(ApiError::missing(format!(
                "What {path} was before is gone. Nothing moved."
            )));
        }
    }
    if let Some(commit) = &last.commit {
        let paths: Vec<String> = last
            .changes
            .iter()
            .map(|change| change.path.clone())
            .collect();
        let repo = Repository::of(folder)
            .ok_or_else(|| ApiError::busy("This folder is not in a git repository"))?;
        let files = without(&paths, &repo.ignored(&paths));
        repo.take_back(&commit.name, &files)
            .map_err(|error| ApiError::busy(format!("{error}. Nothing moved.")))?;
    }
    for Change { path, .. } in &last.changes {
        for place in [folder.join(path), copies.base().join(path)] {
            remove(&place)?;
            copy_entry(&replaced.join(path), &place)?;
        }
    }
    // Else they would go again at the next answer.
    let alone = filing::of(app, c).is_some_and(|filing| filing != Filing::Ask);
    if alone {
        filing::stop(app, &c.id)?;
    }
    let pending = copies.pending();
    let said = said(last, &folders::shown(folder, &app.config.home), alone);
    app.store.update(&c.id, |c| {
        c.rest();
        c.set_pending(pending);
        if let Some(filed) = c.filed.iter_mut().find(|filed| filed.id == last.id) {
            filed.undone = true;
        }
        if let Some(commit) = &last.commit {
            c.proposal = Some(Proposal {
                analysis: String::new(),
                message: commit.message.clone(),
            });
        }
        c.say(Role::System, said, now());
    })
}

/// What was taken back, for the log.
fn said(last: &Filed, folder: &str, alone: bool) -> String {
    let count = plural(last.changes.len(), "file");
    let commit = last.commit.as_ref().map_or(String::new(), |commit| {
        format!(
            " The commit {} is gone from {}.",
            commit.name, commit.branch
        )
    });
    let asks = if alone {
        " From now on nothing goes there without asking."
    } else {
        ""
    };
    format!("Taken back: {folder} is as it was before {count}, which wait again.{commit}{asks}")
}
