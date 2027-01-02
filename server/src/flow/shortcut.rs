//! What the user says with `#` and a name first: it goes somewhere else than to the agent of the session.

use std::path::Path;
use std::sync::Arc;

use fennec_core::conversation::{Conversation, Role};
use fennec_core::shortcut::Shortcut;
use fennec_core::text::shorten;

use crate::error::{ApiError, Result};
use crate::factory::tasks;
use crate::fennec::Fennec;
use crate::flow::chat;
use crate::library;
use crate::memory;
use crate::store::now;
use crate::workspace::commands;

/// How much of a task the log shows.
const TOLD: usize = 120;

/// Sends these words where the user wants them. Gives the session to show: the one that starts, else the same.
pub fn send(app: &Arc<Fennec>, id: &str, goes: Shortcut, what: &str) -> Result<String> {
    let c = app.store.get(id)?;
    let name = goes.name();
    if c.is_work() {
        return Err(ApiError::invalid(format!(
            "#{name} works in your sessions, not in a work of the factory"
        )));
    }
    if what.is_empty() {
        let expects = goes.expects();
        return Err(ApiError::invalid(format!("Write #{name}, then {expects}")));
    }
    match goes {
        Shortcut::Session | Shortcut::Sub => start(app, &c, what, goes == Shortcut::Session),
        Shortcut::Task => {
            tasks::add(app, c.source.as_deref().unwrap_or_default(), what, "")?;
            let said = format!("Added to your tasks: {}", shorten(what, TOLD));
            app.store.update(id, |c| c.say(Role::System, said, now()))?;
            Ok(id.into())
        }
        Shortcut::Remember => memory::remember(app, id, what).map(|()| id.into()),
    }
}

/// Starts a session on the same folder with these words, beside this one when it is `apart`, else under it. It thinks
/// with the same model. What the user allowed in this session stays in this session.
fn start(app: &Arc<Fennec>, from: &Conversation, what: &str, apart: bool) -> Result<String> {
    let source = from.source.as_deref().map(Path::new);
    if source.is_some_and(|source| !source.is_dir()) {
        return Err(ApiError::missing("The folder is no longer there"));
    }
    // Before the copy: a refusal leaves nothing behind.
    commands::words(&app.config.home, source, what)?;
    let made = app
        .store
        .make(source, |c| c.mind.clone_from(from.own_mind()))?;
    library::follow(app, &made.id, from, apart)?;
    chat::hear(app, &made.id, what)?;
    Ok(made.id)
}
