//! The commands: what can be called for what is typed, and keeping a new one.

use std::path::PathBuf;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use fennec_core::view::commands::{Around, Menu, called_in, last_called};
use fennec_core::view::mentions::mentions;
use fennec_core::view::mind::MindView;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::Result;
use crate::fennec::Fennec;
use crate::http::blocking;
use crate::http::body::Body;
use crate::workspace::commands::{self, NewCommand};
use crate::workspace::folders;
use crate::workspace::skills;
use crate::workspace::tree;

/// Where one is: in a session, else in the folder a new one starts in.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Here {
    /// The session, "" for a new one.
    id: String,
    /// The folder of a new one, "" for none.
    folder: String,
}

/// What is typed, and where.
#[derive(Debug, Deserialize)]
pub struct Typed {
    /// The line.
    typed: String,
    /// Where one is.
    #[serde(flatten)]
    here: Here,
}

/// A command to keep, and from where.
#[derive(Debug, Deserialize)]
pub struct Kept {
    /// Where one is.
    #[serde(flatten)]
    here: Here,
    /// The command.
    #[serde(flatten)]
    new: NewCommand,
}

impl Here {
    /// The files the agent has, or will have, that can be named. Neither the secrets of the user nor what a tool can write
    /// again: they are not in the copy.
    fn files(&self, app: &Fennec, asked: &str) -> Result<Menu> {
        let pending = match self.id.as_str() {
            "" => Vec::new(),
            id => app.store.get(id)?.pending,
        };
        let changed = pending.iter().map(|change| change.path.as_str()).collect();
        let files = match (self.id.as_str(), self.project(app)?) {
            ("", None) => return Ok(Menu::default()),
            ("", Some(folder)) => tree::taken(&folder),
            (id, _) => tree::files(&app.store.copies(id).work()),
        };
        Ok(mentions(asked, files.keys().map(String::as_str), &changed))
    }

    /// The folder of the project, when there is one.
    fn project(&self, app: &Fennec) -> Result<Option<PathBuf>> {
        if !self.id.is_empty() {
            return Ok(app.store.get(&self.id)?.source.map(PathBuf::from));
        }
        if self.folder.is_empty() {
            return Ok(None);
        }
        folders::open(&app.config.places()?, &self.folder).map(Some)
    }
}

/// What can be called for what is typed.
pub async fn menu(
    State(app): State<Arc<Fennec>>,
    Query(Typed { typed, here }): Query<Typed>,
) -> Result<Json<Menu>> {
    let read = blocking(app, move |app| {
        if let Some(asked) = typed.strip_prefix('@') {
            return here.files(app, asked);
        }
        let project = here.project(app)?;
        let session = match here.id.as_str() {
            "" => None,
            id => Some(app.store.get(id)?),
        };
        // An agent of the factory has its model on its own page, and no session beside it.
        let free = session.as_ref().is_none_or(|c| !c.is_work());
        let models = if free {
            let mind = session
                .as_ref()
                .map_or_else(|| app.models.last.read(), |c| c.mind.clone());
            MindView::of_session(&mind, &app.models.known()).models
        } else {
            Vec::new()
        };
        let found = skills::known(&app.config.home, project.as_deref());
        let skills: Vec<_> = found.into_iter().map(|found| found.skill).collect();
        // Every session is read for it: only for the list that shows it.
        let recent = match typed.as_str() {
            "/" => last_called(app.store.pick(|c| Some(called_in(c))).concat()),
            _ => Vec::new(),
        };
        let around = Around {
            commands: &commands::known(&app.config.home, project.as_deref()),
            skills: &skills,
            recent: &recent,
            models: &models,
            session: free && session.is_some(),
        };
        Ok(Menu::of(&typed, around))
    });
    read.await.map(Json)
}

/// Keeps a command. Answers with how to call it.
pub async fn keep(
    State(app): State<Arc<Fennec>>,
    Body(Kept { here, new }): Body<Kept>,
) -> Result<(StatusCode, Json<Value>)> {
    let kept = blocking(app, move |app| {
        let project = here.project(app)?;
        commands::keep(&app.config.home, project.as_deref(), &new)?;
        Ok(json!({ "call": format!("/{}", new.name) }))
    });
    Ok((StatusCode::CREATED, Json(kept.await?)))
}
