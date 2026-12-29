//! The page and its API, on this machine only.

mod body;
mod client;
mod conversations;
mod events;
mod guard;
mod library;
mod machine;
mod own;

use std::io;
use std::sync::Arc;

use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use axum::{Router, middleware};
use tokio::net::TcpListener;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;

/// Largest request.
const LARGEST: usize = 1024 * 1024;

/// Answers requests, for as long as the program lives.
pub async fn serve(app: Arc<Fennec>, listener: TcpListener) -> io::Result<()> {
    axum::serve(listener, router(app)).await
}

/// Every address.
fn router(app: Arc<Fennec>) -> Router {
    let conversation = Router::new()
        .route("/", get(conversations::show))
        .route("/diff", get(conversations::diff))
        .route("/text", get(conversations::text))
        .route("/messages", post(conversations::say))
        .route("/handoff", post(conversations::hand_over))
        .route("/answers", post(conversations::answer))
        .route("/start", post(conversations::start))
        .route("/prepared", post(conversations::revise))
        .route("/remove", post(conversations::remove))
        .route("/cancel", post(conversations::cancel))
        .route("/stop", post(conversations::stop))
        .route("/accept", post(conversations::accept))
        .route("/discard", post(conversations::discard))
        .route("/proposal", post(conversations::propose))
        .route("/app", get(conversations::app).post(conversations::run_app))
        .route("/settings", post(conversations::settle));
    Router::new()
        .route(
            "/api/conversations",
            get(library::tree).post(conversations::create),
        )
        .nest("/api/conversations/{id}", conversation)
        .route("/api/projects/place", post(library::place))
        .route("/api/projects/pin", post(library::pin))
        .route("/api/groups", post(library::add))
        .route("/api/groups/rename", post(library::rename))
        .route("/api/groups/remove", post(library::remove))
        .route("/api/folders", get(machine::folders))
        .route("/api/status", get(machine::status))
        .route("/api/profile", get(machine::profile))
        .route("/api/wake", post(machine::wake))
        .route("/api/events", get(events::listen))
        .fallback(client::file)
        .layer(DefaultBodyLimit::max(LARGEST))
        // Outermost: what is not for the tool itself never reaches a route.
        .layer(middleware::from_fn_with_state(
            Arc::clone(&app),
            guard::sort,
        ))
        .with_state(app)
}

/// Runs work that waits for the disk or for a program away from the threads that answer.
async fn blocking<T: Send + 'static>(
    app: Arc<Fennec>,
    work: impl FnOnce(&Arc<Fennec>) -> Result<T> + Send + 'static,
) -> Result<T> {
    let done = tokio::task::spawn_blocking(move || work(&app)).await;
    done.unwrap_or_else(|_| {
        Err(ApiError::new(
            500,
            "something broke in Fennec, see its terminal",
        ))
    })
}
