//! What is not about a conversation: the folders to pick from, the model, the figures.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use fennec_core::mind::MindChange;
use fennec_core::view::mind::MindView;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::engine::model::Status;
use crate::error::Result;
use crate::fennec::Fennec;
use crate::flow::wake;
use crate::http::blocking;
use crate::http::body::Body;
use crate::profile::sampler::Profile;
use crate::workspace::folders::{self, Folders};

/// A path given in the address.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct At {
    /// The path, "" for the start.
    pub path: String,
}

/// Folders to pick from.
pub async fn folders(
    State(app): State<Arc<Fennec>>,
    Query(at): Query<At>,
) -> Result<Json<Folders>> {
    blocking(app, move |app| {
        folders::list(&app.config.places()?, &at.path)
    })
    .await
    .map(Json)
}

/// A folder to make.
#[derive(Debug, Deserialize)]
pub struct Making {
    /// The folder it goes in, "" for the home.
    inside: String,
    /// Its name.
    name: String,
}

/// Makes a folder, and lists it.
pub async fn make_folder(
    State(app): State<Arc<Fennec>>,
    Body(Making { inside, name }): Body<Making>,
) -> Result<(StatusCode, Json<Folders>)> {
    let made = blocking(app, move |app| {
        folders::create(&app.config.places()?, &inside, &name)
    });
    Ok((StatusCode::CREATED, Json(made.await?)))
}

/// Which session is looked at.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Seen {
    /// Its id, "" for a new one.
    session: String,
}

/// The model that answers in a session, and how much it holds.
pub async fn status(
    State(app): State<Arc<Fennec>>,
    Query(seen): Query<Seen>,
) -> Result<Json<Status>> {
    let answers = blocking(app, move |app| {
        // One that was just deleted is not worth a refusal.
        let c = app.store.get(&seen.session).ok();
        let mind = c.map_or_else(|| app.models.last.read(), |c| c.thinks_with().clone());
        Ok(app.models.status(&mind))
    });
    answers.await.map(Json)
}

/// What a new session thinks with, and what else there is.
pub async fn mind(State(app): State<Arc<Fennec>>) -> Result<Json<MindView>> {
    let read = blocking(app, |app| {
        let last = app.models.last.read();
        Ok(MindView::of_session(&last, &app.models.known()))
    });
    read.await.map(Json)
}

/// Chooses what new sessions think with.
pub async fn think(
    State(app): State<Arc<Fennec>>,
    Body(change): Body<MindChange>,
) -> Result<Json<MindView>> {
    let changed = blocking(app, move |app| {
        let known = app.models.known();
        app.models.last.change(|last| {
            last.change(&change, &known)?;
            Ok(MindView::of_session(last, &known))
        })
    });
    changed.await.map(Json)
}

/// What Fennec costs, and where the time goes.
pub async fn profile(State(app): State<Arc<Fennec>>) -> Json<Profile> {
    Json(app.profile.look())
}

/// The user starts to type: the model wakes up meanwhile.
pub async fn wake(State(app): State<Arc<Fennec>>, Body(_): Body<Value>) -> Json<Value> {
    wake::wake(&app);
    Json(json!({}))
}
