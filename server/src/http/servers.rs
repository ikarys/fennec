//! The servers of the project of a session: what it can start, what the user does with them, and what one prints.

use std::sync::Arc;

use axum::Json;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Path, State};
use axum::response::Response;
use fennec_core::servers::Recipe;
use fennec_core::view::servers::Offers;
use serde::Deserialize;
use serde_json::Value;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::http::blocking;
use crate::http::body::Body;
use crate::http::conversations::act;
use crate::http::terminal::link;
use crate::machine::servers;

/// What to do with a server.
#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Order {
    /// Add one, or change the one of this number.
    Write {
        /// Which one, absent for a new one.
        id: Option<u64>,
        /// How it starts.
        #[serde(flatten)]
        recipe: Recipe,
        /// Start it then.
        #[serde(default)]
        start: bool,
    },
    /// Start one, again when it runs.
    Start {
        /// Which one.
        id: u64,
    },
    /// Stop one.
    Stop {
        /// Which one.
        id: u64,
    },
    /// Stop one and forget it.
    Remove {
        /// Which one.
        id: u64,
    },
}

/// The folder of a session.
fn project(app: &Fennec, id: &str) -> Result<String> {
    let source = app.store.get(id)?.source.clone();
    source.ok_or_else(|| ApiError::invalid("this session has no folder"))
}

/// What the project of a session can start.
pub async fn offers(
    State(app): State<Arc<Fennec>>,
    Path(id): Path<String>,
) -> Result<Json<Offers>> {
    let read = blocking(app, move |app| {
        Ok(servers::offers(app, &project(app, &id)?))
    });
    read.await.map(Json)
}

/// Does something with a server of the project of a session.
pub async fn order(
    State(app): State<Arc<Fennec>>,
    Path(id): Path<String>,
    Body(order): Body<Order>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        let project = project(app, id)?;
        let runs = &app.machine.servers;
        match order {
            Order::Write { id, recipe, start } => {
                let id = servers::write(app, &project, id, recipe)?;
                if start {
                    runs.start(app, &project, id)?;
                }
            }
            Order::Start { id } => runs.start(app, &project, id)?,
            Order::Stop { id } => {
                app.servers.read().get(&project, id)?;
                runs.stop(id);
            }
            Order::Remove { id } => servers::remove(app, &project, id)?,
        }
        Ok(())
    })
    .await
}

/// Shows what a server prints, and types in it. It starts nothing.
pub async fn output(
    State(app): State<Arc<Fennec>>,
    Path((id, server)): Path<(String, u64)>,
    socket: WebSocketUpgrade,
) -> Result<Response> {
    let terminal = blocking(app, move |app| {
        app.servers.read().get(&project(app, &id)?, server)?;
        app.machine.servers.terminal(server)
    })
    .await?;
    Ok(socket.on_upgrade(|socket| link(terminal, socket)))
}
