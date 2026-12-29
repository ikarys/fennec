//! The conversations: read one, and everything the user can do in it.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use fennec_core::changes::Passage;
use fennec_core::view::item::Item;
use fennec_core::view::queue::{NO_FOLDER, Queue, key_of};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::flow::framing::{self, Brief};
use crate::flow::{self, chat};
use crate::http::blocking;
use crate::http::body::Body;
use crate::http::library;
use crate::http::machine::At;
use crate::preview::pages::{self, Pages};
use crate::profile::timing;
use crate::review::accept::{self, Accepted, Decision};
use crate::review::{diff, proposal};
use crate::store::now;
use crate::workspace::{folders, tree};

/// Largest folder that is copied.
const LARGEST: u64 = 1024 * 1024 * 1024;

/// The program, as handlers get it.
type App = State<Arc<Fennec>>;

/// Which conversations to list.
#[derive(Debug, Deserialize)]
pub struct Filter {
    /// Key of a project, all of them when not given.
    project: Option<String>,
}

/// A conversation, with what it made.
#[derive(Serialize)]
struct Shown<'a> {
    /// The conversation.
    #[serde(flatten)]
    item: Item<'a>,
    /// What it made.
    #[serde(flatten)]
    pages: Pages,
}

/// Where a new conversation works.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct New {
    /// The user's folder, "" for none.
    source: String,
    /// A group of this folder's project, "" for none.
    group: String,
}

/// Something the user says.
#[derive(Debug, Deserialize)]
pub struct Said {
    /// The message.
    text: String,
}

/// Answers to the questions of a plan, in their order.
#[derive(Debug, Deserialize)]
pub struct Answers {
    /// One per question.
    answers: Vec<String>,
}

/// What the user chose for a conversation. What is absent stays as it is.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// A proved work is accepted and committed without asking.
    auto_commit: Option<bool>,
    /// The group it is in, "" for none.
    group: Option<String>,
}

/// The queue.
pub async fn list(State(app): App, Query(filter): Query<Filter>) -> Result<Json<Queue>> {
    blocking(app, move |app| {
        Ok(Queue::of(&app.store.all(), filter.project.as_deref()))
    })
    .await
    .map(Json)
}

/// Starts a conversation, on a copy of a folder or on nothing.
pub async fn create(State(app): App, Body(new): Body<New>) -> Result<(StatusCode, Json<Value>)> {
    let made = blocking(app, move |app| {
        let _span = timing::span("folder copy");
        let source = match new.source.trim() {
            "" => None,
            text => Some(folders::open(&app.config.home, text)?),
        };
        if source
            .as_deref()
            .is_some_and(|source| tree::measure(source) > LARGEST)
        {
            return Err(ApiError::invalid(
                "This folder is too big to copy (over 1 GB)",
            ));
        }
        let project = source.as_ref().map(|path| path.display().to_string());
        let project = project.as_deref().unwrap_or(NO_FOLDER);
        if !new.group.is_empty() {
            // Before the copy: a refusal leaves nothing behind.
            app.library.read().known(project, &new.group)?;
        }
        let c = app.store.create(source.as_deref())?;
        library::file(app, &c.id, project, &new.group)?;
        shown(app, &c.id)
    });
    Ok((StatusCode::CREATED, Json(made.await?)))
}

/// One conversation.
pub async fn show(State(app): App, Path(id): Path<String>) -> Result<Json<Value>> {
    act(app, id, |_, _| Ok(())).await
}

/// What changed in one file.
pub async fn diff(
    State(app): App,
    Path(id): Path<String>,
    Query(at): Query<At>,
) -> Result<Json<Value>> {
    let found = blocking(app, move |app| {
        if !app
            .store
            .get(&id)?
            .pending
            .iter()
            .any(|change| change.path == at.path)
        {
            return Err(ApiError::missing("This file is no longer waiting"));
        }
        let copies = app.store.copies(&id);
        Ok(json!({ "diff": diff::unified(&copies.base(), &copies.work(), &at.path) }))
    });
    found.await.map(Json)
}

/// A Markdown file, with what changed in it.
pub async fn text(
    State(app): App,
    Path(id): Path<String>,
    Query(at): Query<At>,
) -> Result<Json<Vec<Passage>>> {
    let read = blocking(app, move |app| {
        app.store.get(&id)?;
        pages::text(&app.store.copies(&id), &at.path)
    });
    read.await.map(Json)
}

/// Says something.
pub async fn say(
    State(app): App,
    Path(id): Path<String>,
    Body(said): Body<Said>,
) -> Result<Json<Value>> {
    if said.text.trim().is_empty() {
        return Err(ApiError::invalid("Write something first"));
    }
    act(app, id, move |app, id| chat::hear(app, id, &said.text)).await
}

/// Hands the work over: asks for a plan.
pub async fn hand_over(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, |app, id| framing::begin(app, id, Brief::default())).await
}

/// Answers the questions of a plan.
pub async fn answer(
    State(app): App,
    Path(id): Path<String>,
    Body(given): Body<Answers>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        chat::settle(app, id, &given.answers)
    })
    .await
}

/// Approves the plan.
pub async fn start(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, |app, id| {
        app.store.change(id, |c| Ok(c.approve(now())?))
    })
    .await
}

/// Drops the plan.
pub async fn cancel(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, |app, id| {
        app.store.change(id, |c| Ok(c.drop_plan()?))
    })
    .await
}

/// Stops what runs.
pub async fn stop(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, |app, id| flow::stop(app, id)).await
}

/// Accepts files, and commits them when asked.
pub async fn accept(
    State(app): App,
    Path(id): Path<String>,
    Body(decision): Body<Decision>,
) -> Result<Json<Accepted>> {
    blocking(app, move |app| accept::accept(app, &id, &decision))
        .await
        .map(Json)
}

/// Drops every change that waits.
pub async fn discard(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, |app, id| accept::discard(app, id)).await
}

/// Has the commit message written.
pub async fn propose(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, proposal::begin).await
}

/// Keeps what the user chose.
pub async fn settle(
    State(app): App,
    Path(id): Path<String>,
    Body(settings): Body<Settings>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        if let Some(group) = &settings.group {
            library::file(app, id, key_of(&app.store.get(id)?), group)?;
        }
        if let Some(auto_commit) = settings.auto_commit {
            app.store.update(id, |c| c.auto_commit = auto_commit)?;
        }
        Ok(())
    })
    .await
}

/// Does something in a conversation, then answers with what it became.
async fn act(
    app: Arc<Fennec>,
    id: String,
    action: impl FnOnce(&Arc<Fennec>, &str) -> Result<()> + Send + 'static,
) -> Result<Json<Value>> {
    let done = blocking(app, move |app| {
        action(app, &id)?;
        shown(app, &id)
    });
    done.await.map(Json)
}

/// A conversation as its page shows it.
fn shown(app: &Fennec, id: &str) -> Result<Value> {
    let c = app.store.get(id)?;
    let pages = pages::made(&c, &app.store.copies(id), app.config.port);
    let shown = Shown {
        item: Item::of(&c, accept::place(app, &c)),
        pages,
    };
    serde_json::to_value(shown).map_err(|error| ApiError::new(500, error.to_string()))
}
