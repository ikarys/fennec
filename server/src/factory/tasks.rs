//! The tasks of the user: written once, then given to an agent, to a workflow or to a session.

use std::sync::{Arc, Mutex};

use fennec_core::factory::backlog::{Backlog, Rewrite, Todo};
use fennec_core::view::factory::{SESSION, free};

use crate::error::{ApiError, Result};
use crate::factory::works::{self, folder};
use crate::fennec::Fennec;
use crate::flow::chat;
use crate::library;
use crate::store::{lock, now};

/// Held while a task is given: two pages cannot start the same one twice.
static GIVING: Mutex<()> = Mutex::new(());

/// Writes a task, and gives it right away unless `to` is "". Gives its id, and the one of what was started.
pub fn add(app: &Arc<Fennec>, project: &str, text: &str, to: &str) -> Result<(String, String)> {
    let project = place(app, project)?;
    let id = change(app, |backlog| Ok(backlog.add(text, &project, now())?))?;
    if to.is_empty() {
        return Ok((id, String::new()));
    }
    match give(app, &id, to) {
        Ok(work) => Ok((id, work)),
        Err(error) => {
            // The page still has the words: kept here too, they would be there twice.
            change(app, |backlog| Ok(backlog.remove(&id)?))?;
            Err(error)
        }
    }
}

/// Gives a task to an agent, to a workflow or to a session. Gives the id of the conversation it starts.
pub fn give(app: &Arc<Fennec>, id: &str, to: &str) -> Result<String> {
    let _one = lock(&GIVING);
    let todo = app.tasks.read().open(id)?.clone();
    if !is_free(app, &todo) {
        return Err(ApiError::busy(
            "This task is already given: stop its work, or decide on it first",
        ));
    }
    let said = todo.said();
    let work = if to == SESSION {
        library::start(app, &todo.project, "", &said)?.id
    } else {
        works::give(app, to, &todo.project, &said)?
    };
    change(app, |backlog| Ok(backlog.link(id, &work)?))?;
    if to == SESSION {
        chat::hear(app, &work, &said)?;
    }
    Ok(work)
}

/// Changes the words of a task, or its project while nobody is on it.
pub fn rewrite(app: &Fennec, id: &str, mut rewrite: Rewrite) -> Result<()> {
    let todo = app.tasks.read().todo(id)?.clone();
    // The page sends what it shows: a folder that is gone does not keep the rest from being changed.
    rewrite.project = rewrite.project.filter(|project| *project != todo.project);
    if let Some(project) = &mut rewrite.project {
        if !is_free(app, &todo) {
            return Err(ApiError::busy("Its work is already in a project"));
        }
        *project = place(app, project)?;
    }
    change(app, |backlog| Ok(backlog.change(id, rewrite)?))
}

/// Ticks a task, or unticks it.
pub fn tick(app: &Fennec, id: &str, on: bool) -> Result<()> {
    change(app, |backlog| Ok(backlog.tick(id, on, now())?))
}

/// Removes a task. What it was given to goes on.
pub fn remove(app: &Fennec, id: &str) -> Result<()> {
    change(app, |backlog| Ok(backlog.remove(id)?))
}

/// Ticks the task of a work of the factory: the user has all its files.
pub fn accepted(app: &Fennec, work: &str) -> Result<()> {
    change(app, |backlog| {
        backlog.finished(work, now());
        Ok(())
    })
}

/// Nobody is on a task, and nothing in it waits for the user.
fn is_free(app: &Fennec, todo: &Todo) -> bool {
    free(todo, app.store.get(&todo.link).ok().as_ref())
}

/// A folder of the user as a task keeps it, "" for none.
fn place(app: &Fennec, project: &str) -> Result<String> {
    let folder = folder(app, project)?;
    Ok(folder.map_or_else(String::new, |folder| folder.display().to_string()))
}

/// Changes the tasks, and tells the pages.
fn change<T>(app: &Fennec, change: impl FnOnce(&mut Backlog) -> Result<T>) -> Result<T> {
    let given = app.tasks.change(change)?;
    app.store.events.arranged();
    Ok(given)
}
