//! The tasks of the user: written once, then given to an agent, to a workflow or to a session.

use std::sync::{Arc, Mutex};

use fennec_core::conversation::Phase;
use fennec_core::factory::backlog::{Backlog, Rewrite, Todo};
use fennec_core::view::entry::NO_FOLDER;
use fennec_core::view::factory::{SESSION, free, kanban};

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

/// Writes a task for each item of a list, for nobody yet.
pub fn add_each(app: &Fennec, project: &str, text: &str) -> Result<()> {
    let project = place(app, project)?;
    change(app, |backlog| {
        Ok(backlog.add_each(text, &project, now())?)
    })
}

/// Gives a task to an agent, to a workflow or to a session. Gives the id of the conversation it starts.
pub fn give(app: &Arc<Fennec>, id: &str, to: &str) -> Result<String> {
    let _one = lock(&GIVING);
    hand(app, id, to)
}

/// Drops a task on a column of the board. Gives the id of the conversation it starts, "" for none.
pub fn drop_on(app: &Arc<Fennec>, id: &str, column: &str) -> Result<String> {
    let _one = lock(&GIVING);
    let backlog = app.tasks.read();
    let todo = backlog.todo(id)?;
    let given = app.store.get(&todo.link).ok();
    // The page may show what was true a moment ago.
    if column == kanban::WAY
        || !kanban::targets(todo, given.as_ref(), &backlog).contains(&column.to_owned())
    {
        return Err(ApiError::busy("This task cannot go there now"));
    }
    if column == kanban::DONE {
        tick(app, id, true)?;
        return Ok(String::new());
    }
    let mine = backlog.columns.iter().find(|one| one.id == column);
    let to = mine.map(|one| {
        let free = kanban::first_free(&one.takers, &app.factory.read(), &app.store.all());
        free.ok_or_else(|| ApiError::busy("Nobody in this column takes work now"))
    });
    let to = to.transpose()?;
    // In line, nobody began: its work leaves with it. One that just started refuses.
    if given.is_some_and(|c| c.is_work() && c.phase == Phase::Queued) {
        works::remove(app, &todo.link)?;
    }
    let Some(to) = to else {
        change(app, |backlog| Ok(backlog.take_back(id)?))?;
        return Ok(String::new());
    };
    hand(app, id, &to)
}

/// Adds a column to the board. Gives its id.
pub fn add_column(app: &Fennec, takers: Vec<String>) -> Result<String> {
    known(app, &takers)?;
    change(app, |backlog| Ok(backlog.add_column(takers)?))
}

/// Changes who takes what is dropped on a column.
pub fn set_column(app: &Fennec, id: &str, takers: Vec<String>) -> Result<()> {
    known(app, &takers)?;
    change(app, |backlog| Ok(backlog.set_column(id, takers)?))
}

/// Removes a column. The cards it has go to the others.
pub fn remove_column(app: &Fennec, id: &str) -> Result<()> {
    change(app, |backlog| Ok(backlog.remove_column(id)?))
}

/// Refuses whoever is neither on the team nor a workflow.
fn known(app: &Fennec, takers: &[String]) -> Result<()> {
    let team = app.factory.read();
    for id in takers {
        if team.flow(id).is_err() {
            team.agent(id)?;
        }
    }
    Ok(())
}

/// Same as `give`, once nobody else can give.
fn hand(app: &Arc<Fennec>, id: &str, to: &str) -> Result<String> {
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

/// Puts what is done out of sight, in the project with this key or in all of them (""). Nothing is removed.
pub fn clear(app: &Fennec, project: &str) -> Result<()> {
    let known = ["", NO_FOLDER].contains(&project)
        || app
            .tasks
            .read()
            .todos
            .iter()
            .any(|todo| todo.project == project)
        || app
            .store
            .all()
            .iter()
            .any(|c| c.source.as_deref() == Some(project));
    if !known {
        return Err(ApiError::missing("No such project"));
    }
    change(app, |backlog| {
        backlog.clear(project, now());
        Ok(())
    })
}

/// Ticks the task of a work of the factory: the user has all its files, or says that nothing more is to do.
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
