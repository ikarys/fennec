//! Puts the sessions in the groups the user made.

use crate::error::Result;
use crate::fennec::Fennec;

/// Puts a session in a group of its project, "" for none, and tells the pages.
pub fn file(app: &Fennec, session: &str, project: &str, group: &str) -> Result<()> {
    app.library
        .change(|library| Ok(library.file(session, project, group)?))?;
    app.store.events.arranged();
    Ok(())
}
