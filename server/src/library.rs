//! Puts the sessions where the user wants them: in a group, or under another session.

use fennec_core::conversation::Conversation;
use fennec_core::library::Library;
use fennec_core::view::entry::key_of;
use fennec_core::view::tree::spoke;
use serde::Serialize;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;

/// A session another one can be under.
#[derive(Debug, Serialize)]
pub struct Head {
    /// Which one.
    id: String,
    /// Its name.
    title: String,
}

/// Puts a session under the one of the same project it comes from, or where that one is when it is `apart`, and tells
/// the pages.
pub fn follow(app: &Fennec, session: &str, other: &Conversation, apart: bool) -> Result<()> {
    arrange(app, |library| {
        // The works of the factory are not in the tree: nothing can be under one.
        let apart = apart || other.job.is_some();
        Ok(library.follow(session, &other.id, key_of(other), apart)?)
    })
}

/// Puts a session under another one of its project, and tells the pages.
pub fn put_under(app: &Fennec, session: &str, above: &str) -> Result<()> {
    let (own, head) = (app.store.get(session)?, app.store.get(above)?);
    if own.job.is_some() || head.job.is_some() || key_of(&own) != key_of(&head) {
        return Err(ApiError::busy("a session stays in its project"));
    }
    arrange(app, |library| Ok(library.put_under(session, above)?))
}

/// The sessions this one can be under, the last to speak first.
pub fn heads(app: &Fennec, library: &Library, c: &Conversation) -> Vec<Head> {
    let mut heads = app.store.pick(|other| {
        let fits = other.job.is_none()
            && key_of(other) == key_of(c)
            && library.fits(&c.id, &other.id).is_ok();
        fits.then(|| {
            let (id, title) = (other.id.clone(), other.title.clone());
            (spoke(other), Head { id, title })
        })
    });
    heads.sort_by(|(a, _), (b, _)| b.total_cmp(a));
    heads.into_iter().map(|(_, head)| head).collect()
}

/// Forgets the place of a session that is gone, and tells the pages.
pub fn forget(app: &Fennec, session: &str) -> Result<()> {
    arrange(app, |library| {
        library.forget(session);
        Ok(())
    })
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
