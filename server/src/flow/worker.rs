//! The line of works: one at a time, the oldest first.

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
        match app.store.next_in_line() {
            Some(id) => mission::run(app, &id),
            None => thread::sleep(PULSE),
        }
    }
}
