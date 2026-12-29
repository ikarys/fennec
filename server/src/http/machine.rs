//! What is not about a conversation: the folders to pick from, the model, the figures.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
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
    blocking(app, move |app| folders::list(&app.config.home, &at.path))
        .await
        .map(Json)
}

/// What answers at the model address.
pub async fn status(State(app): State<Arc<Fennec>>) -> Result<Json<Status>> {
    blocking(app, |app| Ok(app.engine.status())).await.map(Json)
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
