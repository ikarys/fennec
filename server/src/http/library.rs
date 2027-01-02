//! The tree of the sessions, and what the user does to arrange it.

use std::path::Path;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
use fennec_core::conversation::Conversation;
use fennec_core::library::Library;
use fennec_core::view::entry::key_of;
use fennec_core::view::factory::calls;
use fennec_core::view::search::Search;
use fennec_core::view::tree::{self, Tree};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::days;
use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::http::blocking;
use crate::http::body::Body;
use crate::library;
use crate::store::now;
use crate::workspace::folders;

/// The program, as handlers get it.
type App = State<Arc<Fennec>>;

/// Where a project goes.
#[derive(Debug, Deserialize)]
pub struct Place {
    /// The project that moves.
    key: String,
    /// The one it is put next to.
    beside: String,
    /// After it, or before.
    after: bool,
}

/// Something a project is, or no longer: kept at the top, or put away.
#[derive(Debug, Deserialize)]
pub struct Switch {
    /// The project.
    key: String,
    /// It is, or no longer.
    on: bool,
}

/// A project.
#[derive(Debug, Deserialize)]
pub struct Which {
    /// Its key.
    key: String,
}

/// A group of a project.
#[derive(Debug, Deserialize)]
pub struct Named {
    /// The project.
    project: String,
    /// The group.
    name: String,
    /// Its new name, for one that is renamed.
    #[serde(default)]
    to: String,
}

/// Every session under its project, narrowed to what is looked for.
pub async fn tree(State(app): App, Query(search): Query<Search>) -> Result<Json<Tree>> {
    let built = blocking(app, move |app| {
        let search = days::read(search, &jiff::Zoned::now());
        let mut tree = Tree {
            serving: app.apps.running(),
            works: calls(&app.tasks.read(), &app.store.works()),
            ..Tree::of(&app.store.sessions(), &app.library.read(), &search)
        };
        for folder in &mut tree.recent {
            folder.path = match folders::shown(Path::new(&folder.path), &app.config.home) {
                path if path.is_empty() => "~".into(),
                path => path,
            };
        }
        Ok(tree.with_older(now()).with_spent(&app.ledger.totals()))
    });
    built.await.map(Json)
}

/// Moves a project beside another one.
pub async fn place(State(app): App, Body(to): Body<Place>) -> Result<Json<Value>> {
    arrange(app, move |library, sessions| {
        known(sessions, &to.key)?;
        known(sessions, &to.beside)?;
        let shown = tree::projects(sessions, library).into_iter();
        let shown = shown.map(|project| project.key).collect();
        library.place(shown, &to.key, &to.beside, to.after);
        Ok(())
    })
    .await
}

/// Keeps a project at the top, or no longer.
pub async fn pin(State(app): App, Body(pin): Body<Switch>) -> Result<Json<Value>> {
    arrange(app, move |library, sessions| {
        known(sessions, &pin.key)?;
        library.pin(&pin.key, pin.on);
        Ok(())
    })
    .await
}

/// Puts a project away with its sessions, or takes it back.
pub async fn archive(State(app): App, Body(put): Body<Switch>) -> Result<Json<Value>> {
    let done = blocking(app, move |app| {
        library::archive_project(app, &put.key, put.on)?;
        Ok(json!({}))
    });
    done.await.map(Json)
}

/// Takes a project out of Fennec, with its sessions.
pub async fn leave(State(app): App, Body(which): Body<Which>) -> Result<Json<Value>> {
    let done = blocking(app, move |app| {
        library::remove_project(app, &which.key)?;
        Ok(json!({}))
    });
    done.await.map(Json)
}

/// Adds a group.
pub async fn add(State(app): App, Body(group): Body<Named>) -> Result<Json<Value>> {
    arrange(app, move |library, sessions| {
        known(sessions, &group.project)?;
        Ok(library.add_group(&group.project, &group.name)?)
    })
    .await
}

/// Renames a group.
pub async fn rename(State(app): App, Body(group): Body<Named>) -> Result<Json<Value>> {
    arrange(app, move |library, sessions| {
        let inside = within(sessions, &group.project);
        Ok(library.rename_group(&group.project, &group.name, &group.to, inside)?)
    })
    .await
}

/// Removes a group. Its sessions stay in the project.
pub async fn remove(State(app): App, Body(group): Body<Named>) -> Result<Json<Value>> {
    arrange(app, move |library, sessions| {
        let inside = within(sessions, &group.project);
        Ok(library.remove_group(&group.project, &group.name, inside)?)
    })
    .await
}

/// Changes the arrangement, knowing every session, and tells the pages.
async fn arrange(
    app: Arc<Fennec>,
    change: impl FnOnce(&mut Library, &[Conversation]) -> Result<()> + Send + 'static,
) -> Result<Json<Value>> {
    let done = blocking(app, move |app| {
        let sessions = app.store.sessions();
        app.library.change(|library| change(library, &sessions))?;
        app.store.events.arranged();
        Ok(json!({}))
    });
    done.await.map(Json)
}

/// Refuses a project that holds no session.
fn known(sessions: &[Conversation], project: &str) -> Result<()> {
    if within(sessions, project).next().is_some() {
        Ok(())
    } else {
        Err(ApiError::missing("unknown project"))
    }
}

/// The sessions of a project, by id.
fn within<'a>(sessions: &'a [Conversation], project: &str) -> impl Iterator<Item = &'a str> {
    let inside = sessions.iter().filter(move |c| key_of(c) == project);
    inside.map(|c| c.id.as_str())
}
