//! A session prepared from another one, when the user asks for it.

use std::path::Path;

use fennec_core::conversation::{Conversation, Role};
use fennec_core::prepared::Prepared;
use serde::Serialize;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::library;
use crate::store::now;

/// A prepared session, as the one it comes from shows it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Beside {
    /// Which one.
    id: String,
    /// Its name.
    title: String,
    /// The group it is in, "" for none.
    group: String,
}

/// Prepares a session from `from`, and says there how it went.
pub fn prepare(app: &Fennec, from: &str, prepared: Prepared) -> Result<()> {
    let said = match create(app, &app.store.get(from)?, prepared) {
        Ok(title) => format!("Prepared a session: {title}"),
        Err(error) => format!("Could not prepare the session: {}", error.message),
    };
    app.store.update(from, |c| c.say(Role::System, said, now()))
}

/// Creates it on the same folder, under it unless the user wants it apart. Gives its name.
fn create(app: &Fennec, from: &Conversation, prepared: Prepared) -> Result<String> {
    let (title, apart) = (prepared.title.clone(), prepared.apart);
    let source = from.source.as_deref().map(Path::new);
    if source.is_some_and(|source| !source.is_dir()) {
        return Err(ApiError::missing("the folder is no longer there"));
    }
    let fill = |c: &mut Conversation| {
        c.mind.clone_from(&from.mind);
        c.prepare(prepared);
    };
    let id = app.store.make(source, fill)?.id;
    library::follow(app, &id, from, apart)?;
    Ok(title)
}

/// The last session prepared from this one that nobody started yet. The tree has the others.
pub fn beside(app: &Fennec, from: &str) -> Option<Beside> {
    let (id, title) = app.store.prepared_by(from)?;
    let group = app.library.read().group_of(&id).into();
    Some(Beside { id, title, group })
}

/// Removes a prepared session that nobody started, and its place in the tree.
pub fn remove(app: &Fennec, id: &str) -> Result<()> {
    let from = app.store.remove(id, |c| match &c.prepared {
        Some(prepared) => Ok(prepared.from.clone()),
        None => Err(ApiError::busy("this session has already started")),
    })?;
    library::forget(app, id)?;
    app.store.events.touched(&from);
    Ok(())
}
