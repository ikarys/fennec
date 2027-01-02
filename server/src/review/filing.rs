//! Puts files in the folder without asking, for a session or for all those of a folder, when the user chose so.

use std::path::Path;

use fennec_core::conversation::{Conversation, Phase, Refused};
use fennec_core::filing::{Filing, waits_anyway};
use fennec_core::view::pick::Pick;

use crate::error::Result;
use crate::fennec::Fennec;
use crate::review::accept::{self, Decision};
use crate::review::git::Repository;
use crate::review::losses;
use crate::store::now;
use crate::workspace::catch_up::is_torn;
use crate::workspace::folders;

/// What the user chose for a session. `None` when there is nothing to choose: it has no folder, or the factory has it.
pub fn of(app: &Fennec, c: &Conversation) -> Option<Filing> {
    let source = c.source.as_ref().filter(|_| !c.is_work())?;
    Some(if app.trusted.read().contains(source) {
        Filing::Always
    } else if c.auto_file {
        Filing::Session
    } else {
        Filing::Ask
    })
}

/// The choices of a session that is not started yet: `chosen` in this folder, unless the user trusts all of its
/// sessions. None without a folder.
pub fn before(app: &Fennec, folder: &str, chosen: Option<Filing>) -> Result<Vec<Pick>> {
    if folder.trim().is_empty() {
        return Ok(Vec::new());
    }
    let folder = folders::open(&app.config.places()?, folder)?;
    let trusted = app.trusted.read().contains(&folder.display().to_string());
    let filing = match chosen {
        Some(filing) => filing,
        None if trusted => Filing::Always,
        None => Filing::Ask,
    };
    Ok(filing.picks())
}

/// Keeps what the user chose. The files that wait already go too.
pub fn choose(app: &Fennec, id: &str, filing: Filing) -> Result<()> {
    keep(app, id, filing)?;
    by_itself(app, id)
}

/// From now on, nothing of this session goes in the folder without asking.
pub(super) fn stop(app: &Fennec, id: &str) -> Result<()> {
    keep(app, id, Filing::Ask)
}

/// Writes down what the user chose.
fn keep(app: &Fennec, id: &str, filing: Filing) -> Result<()> {
    let c = app.store.get(id)?;
    let source = c.source.clone().filter(|_| !c.is_work());
    let source = source.ok_or(Refused("This session has no folder to put files in"))?;
    app.trusted.change(|trusted| {
        if filing == Filing::Always {
            trusted.insert(source);
        } else {
            trusted.remove(&source);
        }
        Ok(())
    })?;
    app.store.note(id, |c| {
        c.auto_file = filing == Filing::Session;
        Ok(())
    })
}

/// Whether the files that wait would go at once if the user chose not to be asked any more.
pub fn can_always(app: &Fennec, c: &Conversation) -> bool {
    of(app, c) == Some(Filing::Ask) && !ready(app, c).is_empty()
}

/// The files that wait and need no more than the choice of the user to go.
fn ready(app: &Fennec, c: &Conversation) -> Vec<String> {
    let Some(source) = c.source.as_deref().map(Path::new) else {
        return Vec::new();
    };
    let proved = || c.report.as_ref().is_some_and(|report| report.proof_ok);
    let ripe = match c.phase {
        Phase::Chat => true,
        Phase::Done => proved() && Repository::of(source).is_none(),
        _ => false,
    };
    if !ripe || c.unread_result() || c.at_rest().is_err() {
        return Vec::new();
    }
    let copies = app.store.copies(&c.id);
    let repo = Repository::of(source);
    let lost = losses::of(source, repo.as_ref(), &copies, &c.pending);
    let free = c.pending.iter().filter(|change| {
        !waits_anyway(change)
            && !lost.contains(&change.path)
            && !accept::conflicts(source, &copies, change)
            && !is_torn(&copies.work().join(&change.path))
    });
    free.map(|change| change.path.clone()).collect()
}

/// Puts in the folder what waits, when the user chose so. A file they changed meanwhile, that other agents obey, or
/// whose deletion nothing could undo, still waits for them. A proved work of a repository does too: it ends with a commit to confirm.
pub fn by_itself(app: &Fennec, id: &str) -> Result<()> {
    let c = app.store.get(id)?;
    let chosen = of(app, &c).filter(|filing| *filing != Filing::Ask);
    if chosen.is_none() {
        return Ok(());
    }
    let paths = ready(app, &c);
    if paths.is_empty() {
        return Ok(());
    }
    let decision = Decision {
        paths: Some(paths),
        commit: None,
        alone: chosen,
    };
    let Err(error) = accept::accept(app, id, &decision) else {
        return Ok(());
    };
    app.store.update(id, |c| {
        // Something said meanwhile comes first: the files go after its answer.
        if c.at_rest().is_ok() {
            c.fail(
                &format!("The files were not put in the folder: {}", error.message),
                now(),
            );
        }
    })
}
