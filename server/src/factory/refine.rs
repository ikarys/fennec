//! Has a task made ready for an agent, by a model that reads its project. Nothing is changed here.

use std::fs;
use std::time::Duration;

use fennec_core::factory::refined::{Refined, WISH_WIDTH};
use fennec_core::reply;
use fennec_core::text::head;
use fennec_core::view::mind::locked;

use crate::engine::Ask;
use crate::engine::model::Model;
use crate::error::{ApiError, Result};
use crate::factory::works::folder;
use crate::fennec::Fennec;
use crate::stop::Stop;
use crate::workspace::copies::{Copies, THROWAWAY};
use crate::workspace::tree;

/// Longest time given: the user waits for it.
const LONGEST: Duration = Duration::from_secs(900);

/// Stops what the page asked for once the page no longer waits for it.
#[derive(Debug, Default)]
pub struct Gone(Stop);

impl Gone {
    /// What it stops.
    pub fn stop(&self) -> Stop {
        self.0.clone()
    }
}

impl Drop for Gone {
    fn drop(&mut self) {
        self.0.set();
    }
}

/// Asks a model to make a task ready. It reads a copy of the project, dropped afterwards, and runs no
/// command: what is there is not trusted, and nothing has to be built to be understood.
pub fn ask(app: &Fennec, id: &str, wish: &str, stop: &Stop) -> Result<Refined> {
    let todo = app.tasks.read().open(id)?.clone();
    let source = folder(app, &todo.project)?;
    let (model, effort) = taken(app)?;
    let model = app.models.relay.lend(model)?;
    // With the copies of the sessions: a project can be too big for the memory that /tmp may be.
    let root = tempfile::Builder::new()
        .prefix(THROWAWAY)
        .tempdir_in(&app.config.data)?;
    let copies = Copies::new(root.path().into());
    let (work, memory) = (copies.base(), copies.engine());
    fs::create_dir_all(&work)?;
    if let Some(source) = &source {
        tree::take_folder(source, &work, false)?;
    }
    if stop.is_set() {
        return Err(ApiError::busy("Stopped"));
    }
    let prompt = Refined::prompt(&todo, head(wish, WISH_WIDTH), source.is_some());
    let (guide, large) = (copies.guide(), source.as_deref().map(tree::large));
    let ask = Ask {
        prompt: Some(&prompt),
        model: &model,
        effort: &effort,
        context: app.models.context(&model),
        painter: None,
        work: &work,
        memory: &memory,
        session: None,
        session_length: None,
        past: None,
        large: &large.unwrap_or_default(),
        guide: guide.as_ref().map(|guide| guide.text.as_str()),
        skills: &[],
        remembers: None,
        lent: &[],
        throwaway: false,
        keeps_pictures: false,
        shell: false,
        timeout: LONGEST,
    };
    let said = {
        let _use = app.idle.hold();
        app.engine.ask(&ask, &mut |_| None, stop).text
    };
    // Folders can be closed to writing, which `root` alone does not get through.
    let _ = tree::erase(root.path());
    let failed = |why: String| ApiError::new(502, format!("It could not be refined: {why}"));
    let raw = said.and_then(|said| reply::object(&said).map_err(|error| error.to_string()));
    let there = |path: &str| {
        source
            .as_ref()
            .is_some_and(|source| source.join(path).exists())
    };
    let refined = Refined::read(&raw.map_err(failed)?, there);
    refined.ok_or_else(|| failed("the answer holds no title".into()))
}

/// The model that makes tasks ready, loaded, and the effort to ask of it.
fn taken(app: &Fennec) -> Result<(Model, String)> {
    let (mind, picked) = app.models.refining();
    let silent = || ApiError::new(502, "No model answers now");
    let mut served = app.models.list();
    let known: Vec<_> = served.iter().map(|one| one.known.clone()).collect();
    let wanted = mind.of(&known).map(|one| one.id.clone());
    // Another one could cost more, or send the project where the user did not choose to.
    if picked && wanted.as_ref() != Some(&mind.model) {
        let gone = format!(
            "{} is not there now: pick another model for it in Settings, under Agents",
            mind.model
        );
        return Err(ApiError::new(502, gone));
    }
    let at = served
        .iter()
        .position(|one| Some(&one.known.id) == wanted.as_ref());
    let one = served.swap_remove(at.ok_or_else(silent)?);
    if one.known.locked {
        return Err(ApiError::new(502, locked(&one.known)));
    }
    if !one.known.up {
        let loaded = one.model.load().ok_or_else(silent)?;
        loaded.map_err(|why| {
            ApiError::new(
                502,
                format!("{} could not be loaded: {why}", one.known.label),
            )
        })?;
    }
    let effort = mind.effort_for(&one.known.efforts).to_owned();
    Ok((one.model, effort))
}
