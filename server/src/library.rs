//! Puts the sessions in the groups the user made.

use fennec_core::conversation::Conversation;
use fennec_core::view::entry::key_of;

use crate::error::Result;
use crate::fennec::Fennec;

/// Puts a session of the same project in the same group as another one, and tells the pages.
pub fn file_beside(app: &Fennec, session: &str, other: &Conversation) -> Result<()> {
    let group = app.library.read().group_of(&other.id).to_owned();
    file(app, session, key_of(other), &group)
}

/// Puts a session in a group of its project, "" for none, and tells the pages.
pub fn file(app: &Fennec, session: &str, project: &str, group: &str) -> Result<()> {
    app.library
        .change(|library| Ok(library.file(session, project, group)?))?;
    app.store.events.arranged();
    Ok(())
}
