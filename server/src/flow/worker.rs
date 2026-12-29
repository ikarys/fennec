//! The line of works: one at a time, the sessions of the user first, then the oldest.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::fennec::Fennec;
use crate::flow::mission;

/// Time between two looks at the line when it is empty.
const PULSE: Duration = Duration::from_millis(300);

/// Works for the life of the program.
pub fn run(app: &Arc<Fennec>) {
    loop {
        let team = app.factory.read();
        match app.store.next_in_line(|c| team.holds(c).is_empty()) {
            Some(id) => mission::run(app, &id),
            None => thread::sleep(PULSE),
        }
    }
}
