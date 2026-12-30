//! Has a conversation summed up when the user asks for it, between two answers.

use std::sync::Arc;

use fennec_core::conversation::Role;

use crate::error::Result;
use crate::fennec::Fennec;
use crate::flow::turn;
use crate::flow::{chat, spawn};
use crate::store::now;

/// Starts it. Refused, with the reason, when it cannot be done now or frees nothing.
pub fn begin(app: &Arc<Fennec>, id: &str) -> Result<()> {
    let stop = app.store.stop(id)?;
    let before = app.store.change(id, |c| {
        let before = c.begin_summary()?;
        stop.clear();
        Ok(before)
    })?;
    spawn(app, id, move |app, id| sum_up(app, id, before));
    Ok(())
}

/// Waits for the summary and says what came of it, then answers what was said meanwhile.
fn sum_up(app: &Arc<Fennec>, id: &str, before: u64) -> Result<()> {
    let turn = turn::sum_up(app, id)?;
    let (stop, mut late) = (app.store.stop(id)?, None);
    app.lives.end(id);
    app.store.update(id, |c| {
        c.rest();
        let done = match turn.text {
            _ if stop.is_set() => {
                c.say(Role::System, "Stopped.", now());
                false
            }
            Err(why) => {
                c.fail(&format!("Not summed up: {why}"), now());
                false
            }
            Ok(_) => {
                c.end_summary(before, now());
                true
            }
        };
        c.attach(turn.did.steps, turn.did.took);
        late = done.then(|| c.hear_late(now())).flatten();
    })?;
    if let Some(late) = late {
        chat::go_on(app, id, late);
    }
    Ok(())
}
