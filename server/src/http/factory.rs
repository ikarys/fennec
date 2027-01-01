//! The factory: its screen, its team, its workflows, and the works it is given.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use fennec_core::factory::agent::Change;
use fennec_core::factory::backlog::Rewrite;
use fennec_core::factory::team::{Edit, Team};
use fennec_core::view::factory::listing::Listing;
use fennec_core::view::factory::{Factory, Look, delay};
use fennec_core::view::launch::Launch;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::{ApiError, Result};
use crate::factory::{clock, refine, tasks, works};
use crate::fennec::Fennec;
use crate::http::blocking;
use crate::http::body::Body;
use crate::store::now;
use crate::workspace::folders;

/// The program, as handlers get it.
type App = State<Arc<Fennec>>;

/// Something put on or off.
#[derive(Debug, Deserialize)]
pub struct Switch {
    /// On, or off.
    on: bool,
}

/// How much goes on at the same time.
#[derive(Debug, Deserialize)]
pub struct AtOnce {
    /// Works under way at once.
    works: usize,
}

/// A workflow that is ready.
#[derive(Debug, Deserialize)]
pub struct Wanted {
    /// Which one.
    id: String,
}

/// A task the user writes.
#[derive(Debug, Deserialize)]
pub struct Written {
    /// The folder, "" for none.
    project: String,
    /// What to do: a title, then a note on the next lines.
    text: String,
    /// Who does it, as in `Given`. "" for nobody yet.
    #[serde(default)]
    to: String,
}

/// A text that may be a list of tasks.
#[derive(Debug, Deserialize)]
pub struct Pasted {
    /// The text.
    text: String,
}

/// A list of tasks.
#[derive(Debug, Deserialize)]
pub struct List {
    /// The folder of all of them, "" for none.
    project: String,
    /// The list: a task for each item.
    text: String,
}

/// Who a task is given to.
#[derive(Debug, Deserialize)]
pub struct Given {
    /// An agent, a workflow, or `session`.
    to: String,
}

/// How a task is to be made ready.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Wish {
    /// What the user wants of it, "" for nothing in particular.
    wish: String,
}

/// Where a task is dropped.
#[derive(Debug, Deserialize)]
pub struct Dropped {
    /// The key of the column.
    column: String,
}

/// Where what is done goes out of sight.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Cleared {
    /// The key of a project, "" for all of them.
    project: String,
}

/// Who takes what is dropped on a column.
#[derive(Debug, Deserialize)]
pub struct Takers {
    /// Agents and workflows, by id.
    takers: Vec<String>,
}

/// The screen.
pub async fn show(State(app): App, Query(look): Query<Look>) -> Result<Json<Value>> {
    let built = blocking(app, move |app| {
        let (team, all) = (app.factory.read(), app.store.all());
        let calendar = clock::calendar(&team.agents, &clock::local(now()));
        let known = if look.agent.is_empty() {
            Vec::new()
        } else {
            app.models.known()
        };
        let (library, backlog) = (app.library.read(), app.tasks.read());
        let view = Factory::of(&team, &backlog, &all, &library, &calendar, &look, &known);
        serde_json::to_value(view).map_err(|error| ApiError::new(500, error.to_string()))
    });
    built.await.map(Json)
}

/// Pauses the whole factory, or puts it back to work.
pub async fn halt(State(app): App, Body(halt): Body<Switch>) -> Result<Json<Value>> {
    team(app, move |team| {
        team.halted = halt.on;
        Ok(String::new())
    })
    .await
}

/// Changes how many works can be under way at once. Those that are go on.
pub async fn at_once(State(app): App, Body(wanted): Body<AtOnce>) -> Result<Json<Value>> {
    team(app, move |team| {
        team.allow(wanted.works)?;
        Ok(String::new())
    })
    .await
}

/// Hires a team that is ready.
pub async fn start_up(State(app): App, Body(_): Body<Value>) -> Result<Json<Value>> {
    team(app, |team| {
        team.start_up(now())?;
        Ok(String::new())
    })
    .await
}

/// Who a session can hand its work to.
pub async fn launch(State(app): App) -> Result<Json<Value>> {
    let read = blocking(app, |app| {
        serde_json::to_value(Launch::of(&app.factory.read()))
            .map_err(|error| ApiError::new(500, error.to_string()))
    });
    read.await.map(Json)
}

/// Adds a workflow that is ready, and hires who it needs.
pub async fn add_ready(State(app): App, Body(wanted): Body<Wanted>) -> Result<Json<Value>> {
    team(app, move |team| Ok(team.add_ready(&wanted.id, now())?)).await
}

/// Adds an agent.
pub async fn hire(State(app): App, Body(_): Body<Value>) -> Result<Json<Value>> {
    team(app, |team| Ok(team.hire())).await
}

/// Changes an agent.
pub async fn change(
    State(app): App,
    Path(id): Path<String>,
    Body(mut change): Body<Change>,
) -> Result<Json<Value>> {
    let changed = blocking(app, move |app| {
        let known = if change.model.is_some() || change.effort.is_some() {
            app.models.known()
        } else {
            Vec::new()
        };
        arrange(app, |team| {
            let agent = team.agent_mut(&id)?;
            if let Some(projects) = &mut change.projects {
                // Only a folder that is new to it is looked at: one that is gone can still be taken out.
                for project in projects
                    .iter_mut()
                    .filter(|one| !agent.projects.contains(one))
                {
                    *project = folders::open(&app.config.places()?, project)?
                        .display()
                        .to_string();
                }
            }
            agent.change(change, &known, now())?;
            Ok(String::new())
        })
    });
    changed.await.map(Json)
}

/// Puts an agent to work, or to rest.
pub async fn turn(
    State(app): App,
    Path(id): Path<String>,
    Body(turn): Body<Switch>,
) -> Result<Json<Value>> {
    team(app, move |team| {
        team.agent_mut(&id)?.turn(turn.on, now())?;
        Ok(String::new())
    })
    .await
}

/// Removes an agent. The works it has go on.
pub async fn fire(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    team(app, move |team| {
        team.fire(&id)?;
        Ok(String::new())
    })
    .await
}

/// Has an agent do its mission now.
pub async fn run(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, move |app| works::run_now(app, &id)).await
}

/// Adds a workflow.
pub async fn draw(State(app): App, Body(_): Body<Value>) -> Result<Json<Value>> {
    team(app, |team| Ok(team.draw())).await
}

/// Changes a workflow.
pub async fn edit(
    State(app): App,
    Path(id): Path<String>,
    Body(edit): Body<Edit>,
) -> Result<Json<Value>> {
    team(app, move |team| Ok(team.edit(&id, edit)?)).await
}

/// Removes a workflow. The works that follow it go on.
pub async fn erase(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    team(app, move |team| {
        team.erase(&id)?;
        Ok(String::new())
    })
    .await
}

/// Writes a task, and gives it right away when it says to whom.
pub async fn write(State(app): App, Body(task): Body<Written>) -> Result<Json<Value>> {
    let written = blocking(app, move |app| {
        let (id, work) = tasks::add(app, &task.project, &task.text, &task.to)?;
        Ok(given(app, &id, &work))
    });
    written.await.map(Json)
}

/// A task and the work it started, "" for none, with what makes that one wait.
fn given(app: &Fennec, id: &str, work: &str) -> Value {
    let waits = delay(&app.factory.read(), &app.store.all(), work);
    json!({ "id": id, "work": work, "waits": waits })
}

/// What a text would add if it was split. Writes nothing.
pub async fn split(Body(pasted): Body<Pasted>) -> Json<Listing> {
    Json(Listing::of(&pasted.text))
}

/// Writes a task for each item of a list.
pub async fn write_each(State(app): App, Body(list): Body<List>) -> Result<Json<Value>> {
    act(app, move |app| {
        tasks::add_each(app, &list.project, &list.text)
    })
    .await
}

/// Changes a task.
pub async fn rewrite(
    State(app): App,
    Path(id): Path<String>,
    Body(rewrite): Body<Rewrite>,
) -> Result<Json<Value>> {
    act(app, move |app| tasks::rewrite(app, &id, rewrite)).await
}

/// Gives a task.
pub async fn give(
    State(app): App,
    Path(id): Path<String>,
    Body(taker): Body<Given>,
) -> Result<Json<Value>> {
    let answer = blocking(app, move |app| {
        let work = tasks::give(app, &id, &taker.to)?;
        Ok(given(app, &id, &work))
    });
    answer.await.map(Json)
}

/// Has a task made ready for an agent. Changes nothing: the user keeps what it gives, or not. A page that leaves stops it.
pub async fn refine(
    State(app): App,
    Path(id): Path<String>,
    Body(wish): Body<Wish>,
) -> Result<Json<Value>> {
    let gone = refine::Gone::default();
    let stop = gone.stop();
    let refined = blocking(app, move |app| refine::ask(app, &id, &wish.wish, &stop)).await?;
    Ok(Json(json!(refined)))
}

/// Drops a task on a column of the board.
pub async fn drop_on(
    State(app): App,
    Path(id): Path<String>,
    Body(dropped): Body<Dropped>,
) -> Result<Json<Value>> {
    let answer = blocking(app, move |app| {
        let work = tasks::drop_on(app, &id, &dropped.column)?;
        Ok(given(app, &id, &work))
    });
    answer.await.map(Json)
}

/// Adds a column to the board.
pub async fn add_column(State(app): App, Body(pile): Body<Takers>) -> Result<Json<Value>> {
    let added = blocking(app, move |app| {
        let id = tasks::add_column(app, pile.takers)?;
        Ok(json!({ "id": id }))
    });
    added.await.map(Json)
}

/// Changes who takes what is dropped on a column.
pub async fn set_column(
    State(app): App,
    Path(id): Path<String>,
    Body(pile): Body<Takers>,
) -> Result<Json<Value>> {
    act(app, move |app| tasks::set_column(app, &id, pile.takers)).await
}

/// Removes a column.
pub async fn remove_column(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, move |app| tasks::remove_column(app, &id)).await
}

/// Ticks a task, or unticks it.
pub async fn tick(
    State(app): App,
    Path(id): Path<String>,
    Body(done): Body<Switch>,
) -> Result<Json<Value>> {
    act(app, move |app| tasks::tick(app, &id, done.on)).await
}

/// Puts what is done out of sight.
pub async fn clear(State(app): App, Body(cleared): Body<Cleared>) -> Result<Json<Value>> {
    act(app, move |app| tasks::clear(app, &cleared.project)).await
}

/// Removes a task. What it was given to goes on.
pub async fn forget(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, move |app| tasks::remove(app, &id)).await
}

/// Puts a work first in line.
pub async fn first(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, move |app| works::first(app, &id)).await
}

/// Removes a work.
pub async fn remove(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, move |app| works::remove(app, &id)).await
}

/// Changes the team, and tells the pages. Answers with the id of what was added, "" for nothing.
async fn team(
    app: Arc<Fennec>,
    change: impl FnOnce(&mut Team) -> Result<String> + Send + 'static,
) -> Result<Json<Value>> {
    blocking(app, move |app| arrange(app, change))
        .await
        .map(Json)
}

/// Same as `team`, from a thread that may wait.
fn arrange(app: &Fennec, change: impl FnOnce(&mut Team) -> Result<String>) -> Result<Value> {
    let id = app.factory.change(change)?;
    app.store.events.arranged();
    Ok(json!({ "id": id }))
}

/// Does something with the works.
async fn act(
    app: Arc<Fennec>,
    action: impl FnOnce(&Arc<Fennec>) -> Result<()> + Send + 'static,
) -> Result<Json<Value>> {
    let done = blocking(app, move |app| {
        action(app)?;
        Ok(json!({}))
    });
    done.await.map(Json)
}
