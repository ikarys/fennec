//! Brings a session or a work up to date with the folder of the user, while changes of its agent wait.

use std::mem;
use std::path::Path;
use std::sync::Arc;

use fennec_core::command::{Piece, Words};
use fennec_core::conversation::{Conversation, Heard, Refused, Role};
use fennec_core::prompts;
use fennec_core::text::plural;
use fennec_core::waiting::Late;

use crate::error::Result;
use crate::fennec::Fennec;
use crate::flow::{chat, spawn};
use crate::store::now;
use crate::workspace::catch_up::Caught;

/// Starts it. What was proved is proved again, and the agent puts together what disagrees.
pub fn begin(app: &Arc<Fennec>, id: &str) -> Result<()> {
    let c = app.store.get(id)?;
    let Some(source) = c.source.clone() else {
        return Err(Refused("This session has no folder to follow").into());
    };
    if c.pending.is_empty() {
        return Err(Refused("No file waits: the next message starts from your folder").into());
    }
    if !c.decides_files() {
        return Err(Refused("Its plan or its result waits for you first").into());
    }
    app.store.claim(id, "Bringing it up to date")?;
    spawn(app, id, move |app, id| {
        catch_up(app, id, Path::new(&source))
    });
    Ok(())
}

/// Does it, then whatever its result asks for.
fn catch_up(app: &Arc<Fennec>, id: &str, source: &Path) -> Result<()> {
    let (copies, stop) = (app.store.copies(id), app.store.stop(id)?);
    let caught = app.turns.with(source, || copies.catch_up(source));
    // Even when it failed half-way: the card shows what is there.
    let pending = copies.pending();
    app.store.update(id, |c| c.set_pending(pending))?;
    let caught = caught?;
    let mut recheck = false;
    let late = app.store.change(id, |c| {
        c.say(Role::System, said(&caught), now());
        if !caught.torn.is_empty() && !stop.is_set() {
            return put_together(c, &caught.torn);
        }
        recheck = !caught.changed.is_empty() && c.stands_proved();
        if recheck {
            c.begin_recheck();
            return Ok(None);
        }
        c.rest();
        Ok(c.hear_late(now()))
    })?;
    if recheck {
        return chat::check_again(app, id);
    }
    if let Some(late) = late {
        chat::go_on(app, id, late);
    }
    Ok(())
}

/// Asks the agent to make one of both versions. A work goes back in line for it, and is proved at its end.
fn put_together(c: &mut Conversation, torn: &[String]) -> Result<Option<Late>> {
    c.rest();
    if c.stands_proved() {
        c.leave_unproved();
    }
    let files = torn.join("\n");
    let text = prompts::fill(prompts::TOGETHER, &[("files", &files)]);
    let words = Words {
        text: format!("Put my changes and yours together in {}.", torn.join(", ")),
        prompt: vec![Piece { text, typed: false }],
    };
    let text = words.received();
    // What the user said meanwhile is read after this.
    let waiting = mem::take(&mut c.waiting);
    let heard = c.hear(words, now())?;
    c.waiting = waiting;
    Ok(match heard {
        Heard::Answer { planned } => Some(Late { text, planned }),
        Heard::Noted => None,
    })
}

/// What happened, for the log.
fn said(caught: &Caught) -> String {
    if caught.changed.is_empty() {
        return "Your folder has not changed: nothing to bring in.".into();
    }
    let mut said = format!(
        "Up to date with your folder: {} brought in.",
        plural(caught.changed.len(), "changed file")
    );
    for (what, paths) in [
        ("Changed on both sides and put together", &caught.merged),
        (
            "Changed on both sides at the same lines, for the agent to put together",
            &caught.torn,
        ),
        (
            "Changed on both sides, the version of the agent is the one that waits",
            &caught.kept,
        ),
        (
            "Removed by the agent, back because you changed it",
            &caught.back,
        ),
    ] {
        if !paths.is_empty() {
            said += &format!(" {what}: {}.", paths.join(", "));
        }
    }
    said
}
