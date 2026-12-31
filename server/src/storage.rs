//! What the sessions take on the disk, and what the user does to several of them at once.

use fennec_core::conversation::Conversation;
use fennec_core::view::storage::{Storage, Toll, Weighed};
use fennec_core::view::tree::is_archived;
use serde::Deserialize;

use crate::fennec::Fennec;
use crate::library;
use crate::workspace::copies::Weight;
use crate::workspace::tally::Tally;

/// What to do with several sessions.
#[derive(Debug, Deserialize)]
pub struct Sweep {
    /// The change.
    #[serde(rename = "do")]
    change: Change,
    /// The sessions, by id.
    ids: Vec<String>,
}

/// A change made to several sessions.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Change {
    /// Puts them away.
    Archive,
    /// Deletes them for good.
    Remove,
}

/// Every session of the user with what it takes. `said` is what the last change could not do.
pub fn view(app: &Fennec, said: String) -> Storage {
    let (sessions, all) = weigh(app, app.store.sessions());
    let (_, works) = weigh(app, app.store.works());
    Storage::of(sessions, all.taken(), works.taken(), said)
}

/// What deleting these sessions does. One that is gone already counts for nothing.
pub fn toll(app: &Fennec, ids: &[String]) -> Toll {
    let mut sessions = app.store.sessions();
    sessions.retain(|c| ids.contains(&c.id));
    let (sessions, all) = weigh(app, sessions);
    Toll::of(&sessions, all.freed(), all.taken() - all.freed())
}

/// Does this to each session. One that refuses stays, and the others go on. Gives what was refused, "" for nothing.
pub fn clean(app: &Fennec, sweep: &Sweep) -> String {
    let refused = sweep.ids.iter().filter_map(|id| {
        // Gone already: there is nothing left to do.
        let c = app.store.get(id).ok()?;
        let done = match sweep.change {
            Change::Archive => library::archive(app, id, true),
            Change::Remove => library::remove(app, id),
        };
        let error = done.err()?;
        Some(format!("“{}” stays: {}.", c.title, error.message))
    });
    refused.collect::<Vec<_>>().join(" ")
}

/// Weighs conversations, each one and all together: some of their files may be the same.
fn weigh(app: &Fennec, sessions: Vec<Conversation>) -> (Vec<Weighed>, Tally) {
    let library = app.library.read();
    let mut together = Tally::default();
    let weighed = sessions.into_iter().map(|session| {
        let Weight { past, files, all } = app.store.copies(&session.id).weigh();
        together.add(&all);
        Weighed {
            archived: is_archived(&session, &library),
            bytes: all.taken(),
            past: past.taken(),
            files: files.taken(),
            session,
        }
    });
    (weighed.collect(), together)
}
