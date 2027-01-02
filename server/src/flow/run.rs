//! Runs what the user types after `!` on their machine, with their rights. The agent reads what it prints with the next
//! thing they say.
//!
//! Only what was typed in the line comes here: a text the model wrote, such as a ready answer, is never run.

use std::path::Path;
use std::sync::Arc;

use fennec_core::conversation::Refused;
use fennec_core::live::Live;
use fennec_core::machine::{TOOL, is_by_hand, is_plain, outside};
use fennec_core::ran::{End, Ran};
use fennec_engine::protocol::Report;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::flow::{chat, spawn};
use crate::live;
use crate::machine;
use crate::store::now;
use crate::workspace::folders::shown;

/// Starts a command in the folder of the session. One that asks for a password goes to the terminal.
pub fn begin(app: &Arc<Fennec>, id: &str, typed: &str) -> Result<()> {
    if typed.is_empty() {
        return Err(ApiError::invalid("Write !, then a command"));
    }
    if !is_plain(typed) {
        return Err(ApiError::invalid(
            "This command holds characters that do not show: type it again",
        ));
    }
    let c = app.store.get(id)?;
    if c.is_work() {
        return Err(ApiError::invalid("A work of the factory runs nothing here"));
    }
    // The home in its place would be another folder than the one they think of.
    if c.source
        .as_deref()
        .is_some_and(|source| !Path::new(source).is_dir())
    {
        return Err(ApiError::missing("The folder is no longer there"));
    }
    let command = outside(typed, &app.store.copies(id).work().to_string_lossy());
    let place = shown(&machine::folder(app, &c), &app.config.home);
    if is_by_hand(&command) {
        app.machine.terminals.run(app, id, &command)?;
        return app.store.update(id, |c| {
            let ran = Ran::new(place, c.pending.len(), End::Terminal);
            c.begin_run(&command, ran, now());
        });
    }
    let stop = app.store.stop(id)?;
    app.store.change(id, |c| {
        if c.at_rest().is_err() {
            return Err(Refused("Wait for the end of its answer, or use the terminal").into());
        }
        let ran = Ran::new(place, c.pending.len(), End::Running);
        c.begin_run(&command, ran, now());
        c.busy = true;
        c.activity = format!("{TOOL} {command}");
        stop.clear();
        Ok(())
    })?;
    spawn(app, id, move |app, id| run(app, id, &command));
    Ok(())
}

/// Waits for its end and keeps what it printed, then answers what was said meanwhile.
fn run(app: &Arc<Fennec>, id: &str, command: &str) -> Result<()> {
    let (c, stop) = (app.store.get(id)?, app.store.stop(id)?);
    app.lives.begin(id, Live::new(c.next_step, false, now()));
    let ended = live::follow(app, id, &mut |_| {}, |hear| {
        let text = format!("{TOOL} {command}");
        hear(Report::Step { text });
        let mut printed = |text| drop(hear(Report::Printed { text }));
        machine::typed(app, &c, command, &stop, &mut printed)
    });
    // What it changed in their folder. When it cannot come now, it comes with the next message.
    let _ = app.store.copies(id).refresh(c.source.as_deref());
    app.lives.end(id);
    let late = app.store.update(id, |c| {
        if let Some(ran) = c.running() {
            match &ended {
                Ok((printed, code)) => ran.finish(printed, code.map_or(End::Stopped, End::Code)),
                Err(error) => ran.finish(&format!("It cannot be run: {error}"), End::Stopped),
            }
        }
        c.rest();
        if stop.is_set() {
            return None;
        }
        c.hear_late(now())
    })?;
    if let Some(late) = late {
        chat::go_on(app, id, late);
    }
    Ok(())
}
