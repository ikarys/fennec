//! The line of works: as many at once as the user wants, their sessions first, then the oldest.

use std::collections::BTreeSet;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use crate::fennec::Fennec;
use crate::flow::mission;
use crate::store::lock;

/// Time between two looks at the line when nothing can start.
const PULSE: Duration = Duration::from_millis(300);

/// The works that have a place. One keeps it until all that follows its end is over.
#[derive(Debug, Default)]
pub struct Places {
    /// Their conversations.
    taken: Mutex<BTreeSet<String>>,
    /// One of them left.
    left: Condvar,
}

impl Places {
    /// Who has one now.
    pub fn taken(&self) -> BTreeSet<String> {
        lock(&self.taken).clone()
    }

    /// Waits until one is left, or a moment.
    fn wait(&self) {
        let waited = self.left.wait_timeout(lock(&self.taken), PULSE);
        drop(waited.unwrap_or_else(PoisonError::into_inner));
    }
}

/// The place of a work, left once dropped: even when the work breaks.
struct Seat {
    /// The running program.
    app: Arc<Fennec>,
    /// Who sits there.
    id: String,
}

impl Seat {
    /// Takes one.
    fn take(app: &Arc<Fennec>, id: String) -> Self {
        lock(&app.places.taken).insert(id.clone());
        Self {
            app: Arc::clone(app),
            id,
        }
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        lock(&self.app.places.taken).remove(&self.id);
        self.app.places.left.notify_all();
    }
}

/// Starts the works for the life of the program. Nobody else takes a place.
pub fn run(app: &Arc<Fennec>) {
    loop {
        match next(app) {
            Some(id) => {
                let seat = Seat::take(app, id);
                thread::spawn(move || mission::run(&seat.app, &seat.id));
            }
            None => app.places.wait(),
        }
    }
}

/// The work that can start now. One that has a place is in line while it gets ready: it does not start twice.
fn next(app: &Fennec) -> Option<String> {
    let (team, taken) = (app.factory.read(), app.places.taken());
    if taken.len() >= team.at_once() {
        return None;
    }
    app.store
        .next_in_line(|c| !taken.contains(&c.id) && team.holds(c).is_empty())
}

/// Whether a session of the user waits for a place, and none is free.
pub fn is_awaited(app: &Fennec) -> bool {
    let taken = app.places.taken();
    taken.len() >= app.factory.read().at_once()
        && app
            .store
            .next_in_line(|c| !c.is_work() && !taken.contains(&c.id))
            .is_some()
}
