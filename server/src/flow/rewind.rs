//! Going back to a message: asking a request again, or going on another way in a new session.

use std::sync::Arc;

use fennec_core::changes::Change;
use fennec_core::conversation::{Conversation, Refused};
use fennec_core::rewind::Mark;

use crate::error::Result;
use crate::fennec::Fennec;
use crate::flow::chat;
use crate::library;
use crate::store::now;

/// A message without a mark, or an answer whose request has none.
const NO_WAY_BACK: Refused = Refused("one cannot go back to this message");

/// Marks how things are now, with these files that wait. `None` when one could not come back: a turn is worth more
/// than its mark.
pub fn mark(app: &Fennec, c: &Conversation, pending: &[Change]) -> Option<Mark> {
    if c.is_work() {
        return None;
    }
    let copies = app.store.copies(&c.id);
    let session = c.session.as_deref();
    let length = c
        .session_length
        .or_else(|| app.engine.session_length(&copies.engine(), session))?;
    Some(Mark {
        files: copies.keep(pending).ok()?,
        session: c.session.clone(),
        length,
    })
}

/// Asks the request of a message again, or something else in its place. What is below is dropped.
pub fn replay(app: &Arc<Fennec>, id: &str, said_at: f64, text: Option<String>) -> Result<()> {
    let c = app.store.get(id)?;
    let request = c.request_of(c.marked(said_at)?).ok_or(NO_WAY_BACK)?;
    let text = text.unwrap_or_else(|| c.messages[request].text.clone());
    let asked_at = c.messages[request].at;
    let copies = app.store.copies(id);
    chat::hear_after(app, id, &text, |c| {
        // Looked for again: another page may have gone back meanwhile.
        let mark = c.go_back(c.marked(asked_at)?).ok_or(NO_WAY_BACK)?;
        copies.put_back(&mark.files)?;
        c.set_pending(copies.pending());
        Ok(())
    })
}

/// Starts a session that holds all up to a message, in the same group. Gives its name.
pub fn fork(app: &Fennec, id: &str, said_at: f64) -> Result<String> {
    let c = app.store.get(id)?;
    let (fork, mark) = c.fork(c.marked(said_at)?).ok_or(NO_WAY_BACK)?;
    // Nothing may run while its copies are read.
    let _hold = app.store.hold(id, "Making a fork")?;
    let made = app.store.make_from(id, &mark.files, |new| {
        *new = Conversation {
            id: new.id.clone(),
            created: new.created,
            updated: now(),
            ..fork
        };
    })?;
    let copies = app.store.copies(&made.id);
    let (pending, usage) = (
        copies.pending(),
        app.engine.usage(&copies.engine(), made.session.as_deref()),
    );
    app.store.update(&made.id, |c| {
        c.set_pending(pending);
        // Some engines copy their counts with their sessions: these tokens were spent before it.
        if let (Some(usage), Some(counted)) = (usage, &mut c.counted) {
            (counted.input, counted.output) = (usage.input, usage.output);
        }
    })?;
    library::follow(app, &made.id, &c, true)?;
    Ok(made.id)
}
