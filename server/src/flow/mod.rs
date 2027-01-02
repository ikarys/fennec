//! What happens after the user speaks: an answer, a plan, a work, its proof, its report.

pub mod catch_up;
pub mod chat;
pub mod compact;
pub mod framing;
pub mod judge;
pub mod mission;
pub mod prepare;
pub mod rewind;
pub mod run;
pub mod shortcut;
pub mod turn;
pub mod wake;
pub mod worker;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::thread;

use fennec_core::conversation::Phase;

use crate::error::Result;
use crate::fennec::Fennec;
use crate::store::now;

/// Runs one step of a conversation in the background. Whatever happens, the conversation does not stay busy.
pub fn spawn(
    app: &Arc<Fennec>,
    id: &str,
    step: impl FnOnce(&Arc<Fennec>, &str) -> Result<()> + Send + 'static,
) {
    let (app, id) = (Arc::clone(app), id.to_owned());
    thread::spawn(move || {
        let ended = catch_unwind(AssertUnwindSafe(|| step(&app, &id)));
        let reason = match ended {
            Ok(Ok(())) => return send_hurried(&app, &id),
            Ok(Err(error)) => [error.message, error.detail]
                .join("\n")
                .trim_end()
                .to_owned(),
            Err(_) => "something broke in Fennec, see its terminal".into(),
        };
        app.lives.end(&id);
        // An error here means that the state cannot be written at all: nothing is left to tell it with.
        let _ = app.store.update(&id, |c| {
            c.rest();
            if c.phase == Phase::Framing {
                c.phase = Phase::Chat;
            }
            c.fail(&format!("Error: {reason}"), now());
        });
        send_hurried(&app, &id);
    });
}

/// Stops what runs to send a message that waits, named by its time, or the notes left to a work when none is named.
pub fn hurry(app: &Fennec, id: &str, said_at: Option<f64>) -> Result<()> {
    let stop = app.store.stop(id)?;
    app.store.change(id, |c| {
        match said_at {
            Some(at) => c.hurry(at)?,
            None => c.hurry_notes()?,
        }
        stop.set();
        Ok(())
    })
}

/// Answers the message that what ran was stopped for, if there is one. Every step ends here, however it ended.
fn send_hurried(app: &Arc<Fennec>, id: &str) {
    // A session deleted meanwhile has nothing left to send.
    let (Ok(c), Ok(stop)) = (app.store.get(id), app.store.stop(id)) else {
        return;
    };
    if !c.hurried() {
        return;
    }
    let late = app.store.update(id, |c| {
        let late = c.hear_hurried(now());
        if late.is_some() {
            stop.clear();
        }
        late
    });
    if let Ok(Some(late)) = late {
        chat::go_on(app, id, late);
    }
}

/// Stops what runs for a conversation, or takes it out of the line.
pub fn stop(app: &Fennec, id: &str) -> Result<()> {
    let stop = app.store.stop(id)?;
    app.store.update(id, |c| {
        c.leave_line(now());
        c.forget_hurry();
        stop.set();
    })
}
