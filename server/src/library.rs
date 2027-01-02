//! Puts the sessions where the user wants them: in a group, or under another session.

use fennec_core::conversation::Conversation;
use fennec_core::library::Library;
use fennec_core::view::entry::{NO_FOLDER, key_of};
use fennec_core::view::tree::{is_archived, spoke};
use serde::Serialize;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::machine::servers;
use crate::profile::timing;
use crate::store::now;
use crate::workspace::{commands, folders};

/// A session another one can be under.
#[derive(Debug, Serialize)]
pub struct Head {
    /// Which one.
    id: String,
    /// Its name.
    title: String,
}

/// Starts a session in a folder, "" for none, and in a group of its project, "" for none. `text` is its first message:
/// it is said after, but nothing is made when it cannot be.
pub fn start(app: &Fennec, source: &str, group: &str, text: &str) -> Result<Conversation> {
    let _span = timing::span("folder copy");
    let source = match source.trim() {
        "" => None,
        folder => Some(folders::open(&app.config.places()?, folder)?),
    };
    // Before the copy: a refusal leaves nothing behind.
    commands::words(&app.config.home, source.as_deref(), text)?;
    let project = source.as_ref().map(|path| path.display().to_string());
    let project = project.as_deref().unwrap_or(NO_FOLDER);
    if !group.is_empty() {
        app.library.read().known(project, group)?;
    }
    let last = app.models.last.read();
    let c = app.store.make(source.as_deref(), |c| c.mind = last)?;
    arrange(app, |library| {
        library.file(&c.id, project, group)?;
        // Who starts something there takes it up again.
        library.close(project, None);
        Ok(())
    })?;
    Ok(c)
}

/// Puts a session under the one of the same project it comes from, or where that one is when it is `apart`, and tells
/// the pages.
pub fn follow(app: &Fennec, session: &str, other: &Conversation, apart: bool) -> Result<()> {
    arrange(app, |library| {
        // The works of the factory are not in the tree: nothing can be under one.
        let apart = apart || other.is_work();
        Ok(library.follow(session, &other.id, key_of(other), apart)?)
    })
}

/// Puts a session under another one of its project, and tells the pages.
pub fn put_under(app: &Fennec, session: &str, above: &str) -> Result<()> {
    let (own, head) = (app.store.get(session)?, app.store.get(above)?);
    if own.is_work() || head.is_work() || key_of(&own) != key_of(&head) {
        return Err(ApiError::busy("a session stays in its project"));
    }
    arrange(app, |library| Ok(library.put_under(session, above)?))
}

/// The sessions this one can be under, the last to speak first.
pub fn heads(app: &Fennec, library: &Library, c: &Conversation) -> Vec<Head> {
    let mut heads = app.store.pick(|other| {
        let fits = !other.is_work()
            && key_of(other) == key_of(c)
            && !is_archived(other, library)
            && library.fits(&c.id, &other.id).is_ok();
        fits.then(|| {
            let (id, title) = (other.id.clone(), other.title.clone());
            (spoke(other), Head { id, title })
        })
    });
    heads.sort_by(|(a, _), (b, _)| b.total_cmp(a));
    heads.into_iter().map(|(_, head)| head).collect()
}

/// Puts a session away, or takes it back, and tells the pages. Its project comes back with it.
pub fn archive(app: &Fennec, session: &str, on: bool) -> Result<()> {
    let c = app.store.get(session)?;
    if on {
        idle(&c)?;
    }
    arrange(app, |library| {
        library.archive(session, on.then(now));
        if !on {
            library.close(key_of(&c), None);
        }
        Ok(())
    })
}

/// Puts a project away with all its sessions, or takes it back, and tells the pages. It stays while one of them is under
/// way.
pub fn archive_project(app: &Fennec, project: &str, on: bool) -> Result<()> {
    let sessions = inside(app, project)?;
    if on {
        sessions.iter().try_for_each(idle)?;
    }
    arrange(app, |library| {
        library.close(project, on.then(now));
        Ok(())
    })
}

/// Deletes a session for good, with its copies and its place in the tree, and tells the pages.
pub fn remove(app: &Fennec, session: &str) -> Result<()> {
    idle(&app.store.get(session)?)?;
    // Before its files: what still runs would write some again.
    app.apps.stop(session);
    app.machine.terminals.end(session);
    let from = app.store.remove(session, |c| {
        idle(c)?;
        Ok(c.prepared.as_ref().map(|prepared| prepared.from.clone()))
    })?;
    // The ones it prepared no longer lead to it.
    let prepared = |c: &Conversation| c.prepared.as_ref().is_some_and(|by| by.from == session);
    for id in app.store.pick(|c| prepared(c).then(|| c.id.clone())) {
        app.store.note(&id, |c| {
            if let Some(prepared) = &mut c.prepared {
                prepared.from.clear();
            }
            Ok(())
        })?;
    }
    arrange(app, |library| {
        library.forget(session);
        Ok(())
    })?;
    if let Some(from) = from {
        app.store.events.touched(&from);
    }
    Ok(())
}

/// Takes a project out of Fennec with all its sessions, the archived ones too, and tells the pages. The folder of the user
/// is not touched. Nothing goes while one of them is under way.
pub fn remove_project(app: &Fennec, project: &str) -> Result<()> {
    let sessions = inside(app, project)?;
    sessions.iter().try_for_each(idle)?;
    for session in &sessions {
        remove(app, &session.id)?;
    }
    servers::leave(app, project);
    app.ledger.forget(project)?;
    arrange(app, |library| {
        library.forget_project(project);
        Ok(())
    })
}

/// The sessions of a project, the archived ones too. One without any is unknown.
fn inside(app: &Fennec, project: &str) -> Result<Vec<Conversation>> {
    let mut sessions = app.store.sessions();
    sessions.retain(|c| key_of(c) == project);
    if sessions.is_empty() {
        return Err(ApiError::missing("unknown project"));
    }
    Ok(sessions)
}

/// Refuses a session that is under way, and a work of the factory, which has its own place.
fn idle(c: &Conversation) -> Result<()> {
    if c.is_work() {
        return Err(ApiError::invalid("a work of the factory is removed there"));
    }
    let resting = c.at_rest();
    resting.map_err(|_| ApiError::busy("it is under way: stop it first"))
}

/// Puts a session in a group of its project, "" for none, and tells the pages.
pub fn file(app: &Fennec, session: &str, project: &str, group: &str) -> Result<()> {
    arrange(app, |library| Ok(library.file(session, project, group)?))
}

/// Changes the arrangement, and tells the pages.
fn arrange(app: &Fennec, change: impl FnOnce(&mut Library) -> Result<()>) -> Result<()> {
    app.library.change(change)?;
    app.store.events.arranged();
    Ok(())
}
