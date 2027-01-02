//! The page and its API, on this machine only.

mod body;
mod client;
mod commands;
mod context;
mod conversations;
mod events;
mod factory;
mod guard;
mod handed;
mod insight;
mod library;
mod machine;
mod own;
pub mod relay;
mod servers;
mod settings;
mod terminal;

use std::io;
use std::sync::Arc;

use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use axum::{Router, middleware};
use tokio::net::TcpListener;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::models::relay::PATH;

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
        .route("/reveal", post(conversations::reveal))
        .route("/steps/{step}", get(conversations::step))
        .route("/messages", post(conversations::say))
        .route(
            "/files",
            post(handed::take).layer(DefaultBodyLimit::max(handed::LARGEST)),
        )
        .route("/remarks", post(conversations::remark))
        .route("/keep", post(conversations::keep))
        .route("/unsay", post(conversations::unsay))
        .route("/hurry", post(conversations::hurry))
        .route("/replay", post(conversations::replay))
        .route("/fork", post(conversations::fork))
        .route("/handoff", post(conversations::hand_over))
        .route("/answers", post(conversations::answer))
        .route("/start", post(conversations::start))
        .route("/verdict", post(conversations::judge))
        .route("/prepared", post(conversations::revise))
        .route("/remove", post(conversations::remove))
        .route("/cancel", post(conversations::cancel))
        .route("/context", get(context::show))
        .route("/compact", post(context::compact))
        .route("/seen", post(conversations::look))
        .route("/stop", post(conversations::stop))
        .route("/accept", post(conversations::accept))
        .route("/discard", post(conversations::discard))
        .route("/restore", post(conversations::restore))
        .route("/undo", post(conversations::undo))
        .route("/refresh", post(conversations::refresh))
        .route("/delete", post(conversations::delete))
        .route("/proposal", post(conversations::propose))
        .route("/app", get(conversations::app).post(conversations::run_app))
        .route("/terminal", get(terminal::show).post(terminal::run))
        .route("/servers", get(servers::offers).post(servers::order))
        .route("/servers/{server}/terminal", get(servers::output))
        .route("/errand", post(terminal::decide))
        .route("/settings", post(conversations::settle));
    let factory = Router::new()
        .route("/", get(factory::show))
        .route("/halt", post(factory::halt))
        .route("/at-once", post(factory::at_once))
        .route("/start-up", post(factory::start_up))
        .route("/launch", get(factory::launch))
        .route("/ready", post(factory::add_ready))
        .route("/agents", post(factory::hire))
        .route("/agents/{id}", post(factory::change))
        .route("/agents/{id}/on", post(factory::turn))
        .route("/agents/{id}/run", post(factory::run))
        .route("/agents/{id}/remove", post(factory::fire))
        .route("/flows", post(factory::draw))
        .route("/flows/{id}", post(factory::edit))
        .route("/flows/{id}/remove", post(factory::erase))
        .route("/tasks", post(factory::write))
        .route("/tasks/clear", post(factory::clear))
        .route("/tasks/split", post(factory::split))
        .route("/tasks/each", post(factory::write_each))
        .route("/tasks/{id}", post(factory::rewrite))
        .route("/tasks/{id}/give", post(factory::give))
        .route("/tasks/{id}/refine", post(factory::refine))
        .route("/tasks/{id}/drop", post(factory::drop_on))
        .route("/tasks/{id}/done", post(factory::tick))
        .route("/tasks/{id}/remove", post(factory::forget))
        .route("/columns", post(factory::add_column))
        .route("/columns/{id}", post(factory::set_column))
        .route("/columns/{id}/remove", post(factory::remove_column))
        .route("/works/{id}/first", post(factory::first))
        .route("/works/{id}/remove", post(factory::remove));
    Router::new()
        .route(
            "/api/conversations",
            get(library::tree).post(conversations::create),
        )
        .nest("/api/conversations/{id}", conversation)
        .nest("/api/factory", factory)
        .route("/api/projects/place", post(library::place))
        .route("/api/projects/pin", post(library::pin))
        .route("/api/projects/archive", post(library::archive))
        .route("/api/projects/remove", post(library::leave))
        .route("/api/groups", post(library::add))
        .route("/api/groups/rename", post(library::rename))
        .route("/api/groups/remove", post(library::remove))
        .route("/api/commands", get(commands::menu).post(commands::keep))
        .route("/api/filing", get(conversations::filing))
        .route("/api/hosts", get(conversations::hosts))
        .route(
            "/api/folders",
            get(machine::folders).post(machine::make_folder),
        )
        .route("/api/status", get(machine::status))
        .route("/api/mind", get(machine::mind).post(machine::think))
        .route(
            "/api/settings/models",
            get(settings::models).post(settings::edit_models),
        )
        .route(
            "/api/settings/skills",
            get(settings::skills).post(settings::tell),
        )
        .route("/api/settings/skill", get(settings::skill))
        .route(
            "/api/settings/memory",
            get(settings::memory).post(settings::edit_memory),
        )
        .route("/api/settings/memory/learn", post(settings::learn))
        .route(
            "/api/settings/sessions",
            get(settings::sessions).post(settings::clean),
        )
        .route("/api/settings/sessions/toll", post(settings::toll))
        .route(
            "/api/settings/mcp",
            get(settings::servers).post(settings::edit_mcp),
        )
        .route(
            "/api/settings/agents/{agent}/{way}/terminal",
            get(terminal::door),
        )
        .route("/api/settings/mcp/connect", post(settings::connect_mcp))
        .route("/api/settings/mcp/finish", post(settings::finish_mcp))
        .route(
            &format!("{PATH}/{{ticket}}/v1/{{*call}}"),
            post(relay::pass).layer(DefaultBodyLimit::max(relay::LARGEST)),
        )
        .route("/api/insight", get(insight::show))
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
