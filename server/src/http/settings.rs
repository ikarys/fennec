//! What the user sets for all of Fennec: the models, the skills and the MCP servers.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
use fennec_core::view::mcp::McpView;
use fennec_core::view::memory::MemoryView;
use fennec_core::view::models::ModelsView;
use fennec_core::view::skills::{SkillGroup, SkillPlace, SkillsView, Stands};
use fennec_core::view::storage::{Storage, Toll};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::http::blocking;
use crate::http::body::Body;
use crate::mcp;
use crate::memory;
use crate::models::edit::Edit;
use crate::storage::{self, Sweep};
use crate::workspace::skills::Found;
use crate::workspace::{folders, skills};

/// The models: their servers, which ones are offered, and what new sessions start with.
pub async fn models(State(app): State<Arc<Fennec>>) -> Result<Json<ModelsView>> {
    let read = blocking(app, |app| Ok(app.models.view()));
    read.await.map(Json)
}

/// Changes something about them.
pub async fn edit_models(
    State(app): State<Arc<Fennec>>,
    Body(edit): Body<Edit>,
) -> Result<Json<ModelsView>> {
    let changed = blocking(app, move |app| {
        app.models.edit(edit)?;
        Ok(app.models.view())
    });
    changed.await.map(Json)
}

/// The sessions, with what each one takes on the disk.
pub async fn sessions(State(app): State<Arc<Fennec>>) -> Result<Json<Storage>> {
    let read = blocking(app, |app| Ok(storage::view(app, String::new())));
    read.await.map(Json)
}

/// Puts several sessions away, or deletes them for good.
pub async fn clean(
    State(app): State<Arc<Fennec>>,
    Body(sweep): Body<Sweep>,
) -> Result<Json<Storage>> {
    let done = blocking(app, move |app| {
        let said = storage::clean(app, &sweep);
        Ok(storage::view(app, said))
    });
    done.await.map(Json)
}

/// Sessions that are picked.
#[derive(Debug, Deserialize)]
pub struct Picked {
    /// Their ids.
    ids: Vec<String>,
}

/// What deleting these sessions would free, and lose.
pub async fn toll(
    State(app): State<Arc<Fennec>>,
    Body(picked): Body<Picked>,
) -> Result<Json<Toll>> {
    let read = blocking(app, move |app| Ok(storage::toll(app, &picked.ids)));
    read.await.map(Json)
}

/// What the user keeps from one session to the next.
pub async fn memory(State(app): State<Arc<Fennec>>) -> Result<Json<MemoryView>> {
    let read = blocking(app, |app| Ok(memory::view(app)));
    read.await.map(Json)
}

/// Changes something of it.
pub async fn edit_memory(
    State(app): State<Arc<Fennec>>,
    Body(edit): Body<memory::Edit>,
) -> Result<Json<MemoryView>> {
    let changed = blocking(app, move |app| {
        memory::edit(app, edit)?;
        Ok(memory::view(app))
    });
    changed.await.map(Json)
}

/// Looks for what to keep in the sessions that are picked. Gives the session that does it.
pub async fn learn(
    State(app): State<Arc<Fennec>>,
    Body(picked): Body<Picked>,
) -> Result<Json<Value>> {
    let started = blocking(app, move |app| memory::learn(app, &picked.ids));
    Ok(Json(json!({ "id": started.await? })))
}

/// The MCP servers, and what the agent can do with them.
pub async fn servers(State(app): State<Arc<Fennec>>) -> Result<Json<McpView>> {
    let read = blocking(app, |app| Ok(app.mcp.view()));
    read.await.map(Json)
}

/// Changes something about them.
pub async fn edit_mcp(
    State(app): State<Arc<Fennec>>,
    Body(edit): Body<mcp::Edit>,
) -> Result<Json<McpView>> {
    let changed = blocking(app, move |app| {
        app.mcp.edit(edit)?;
        Ok(app.mcp.view())
    });
    changed.await.map(Json)
}

/// A login to start.
#[derive(Debug, Deserialize)]
pub struct Connect {
    /// The server.
    name: String,
    /// Where the page is: the browser comes back there.
    origin: String,
}

/// Starts the login of the user to an MCP server. Gives the page to log in on.
pub async fn connect_mcp(
    State(app): State<Arc<Fennec>>,
    Body(Connect { name, origin }): Body<Connect>,
) -> Result<Json<Value>> {
    let started = blocking(app, move |app| app.mcp.connect(&name, &origin));
    started.await.map(|page| Json(json!({ "page": page })))
}

/// A login that ends.
#[derive(Deserialize)]
pub struct Came {
    /// The address the browser came back to. It holds what the tokens are asked with.
    address: String,
}

/// Ends the login of the user to an MCP server.
pub async fn finish_mcp(
    State(app): State<Arc<Fennec>>,
    Body(Came { address }): Body<Came>,
) -> Result<Json<McpView>> {
    let ended = blocking(app, move |app| {
        app.mcp.finish(&address)?;
        Ok(app.mcp.view())
    });
    ended.await.map(Json)
}

/// Where skills are looked at.
#[derive(Debug, Deserialize)]
pub struct Where {
    /// The project, as shown, "" for what holds in all of them.
    #[serde(default)]
    project: String,
}

/// The skills that can be used in a place.
pub async fn skills(
    State(app): State<Arc<Fennec>>,
    Query(Where { project }): Query<Where>,
) -> Result<Json<SkillsView>> {
    let read = blocking(app, move |app| skills_in(app, &project));
    read.await.map(Json)
}

/// Skills to tell the agent of, or not.
#[derive(Debug, Deserialize)]
pub struct Tell {
    /// Where, as shown, "" for all the projects.
    project: String,
    /// Their names. What is no skill is left out.
    names: Vec<String>,
    /// The agent is told of them.
    on: bool,
}

/// Tells the agent of skills, or no more.
pub async fn tell(
    State(app): State<Arc<Fennec>>,
    Body(Tell { project, names, on }): Body<Tell>,
) -> Result<Json<SkillsView>> {
    let changed = blocking(app, move |app| {
        let root = root_of(app, &project)?;
        let key = root.as_deref().map(Path::to_string_lossy);
        let found = skills::known(&app.config.home, root.as_deref());
        app.told.change(|told| {
            for one in found.iter().filter(|one| names.contains(&one.skill.name)) {
                told.tell(key.as_deref().unwrap_or_default(), &one.skill.name, on);
            }
            Ok(())
        })?;
        skills_in(app, &project)
    });
    changed.await.map(Json)
}

/// A skill to read.
#[derive(Debug, Deserialize)]
pub struct Which {
    /// The project it is in, as shown, "" for the user's own.
    project: String,
    /// Its name.
    name: String,
}

/// What a skill says to the agent.
pub async fn skill(
    State(app): State<Arc<Fennec>>,
    Query(Which { project, name }): Query<Which>,
) -> Result<Json<Value>> {
    let read = blocking(app, move |app| {
        let home = &app.config.home;
        let root = root_of(app, &project)?;
        let found = skills::known(home, root.as_deref());
        let one = found.iter().find(|one| one.skill.name == name);
        let text = one.and_then(skills::text);
        let text = text.ok_or_else(|| ApiError::missing("This skill is gone"))?;
        Ok(json!({ "text": text }))
    });
    read.await.map(Json)
}

/// The folder of a project as shown, `None` for all of them.
fn root_of(app: &Fennec, project: &str) -> Result<Option<PathBuf>> {
    if project.is_empty() {
        return Ok(None);
    }
    folders::open(&app.config.places()?, project).map(Some)
}

/// What can be used in a project, its own skills first, or the user's own. Every project that has a session is proposed.
fn skills_in(app: &Fennec, project: &str) -> Result<SkillsView> {
    let home = &app.config.home;
    let root = root_of(app, project)?;
    let told = app.told.read();
    let mut found = skills::known(home, root.as_deref());
    let key = root.as_deref().map(Path::to_string_lossy);
    skills::tell(&mut found, key.as_deref().unwrap_or_default(), &told);
    let stands = |one: Found| {
        // Seen from one project, the others do not matter.
        let but = if root.is_none() {
            told.differs(&one.skill.name)
        } else {
            Vec::new()
        };
        Stands {
            skill: one.skill,
            on: one.on,
            but: but
                .into_iter()
                .map(|folder| folders::shown(Path::new(folder), home))
                .collect(),
        }
    };
    let projects: BTreeSet<PathBuf> = app
        .store
        .pick(|c| c.source.as_ref().map(PathBuf::from))
        .into_iter()
        .filter(|folder| folder != home && folder.is_dir())
        .collect();
    let projects = projects.iter().map(|folder| folders::shown(folder, home));
    Ok(SkillsView {
        places: std::iter::once(String::new())
            .chain(projects)
            .map(SkillPlace::of)
            .collect(),
        group: SkillGroup::of(project.into(), found.into_iter().map(stands).collect()),
    })
}
