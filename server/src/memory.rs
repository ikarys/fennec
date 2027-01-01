//! What the user keeps from one session to the next: what an agent is told of it, and what changes it.
//!
//! The agent never writes there. It proposes, and only the user, from the page, has something kept.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fennec_core::conversation::{Conversation, Role};
use fennec_core::learn;
use fennec_core::memory::{Fact, ME, Memory, PROJECT, ROOT};
use fennec_core::view::memory::{MemoryView, label};
use serde::Deserialize;
use tempfile::TempDir;

use crate::engine::Remembers;
use crate::error::Result;
use crate::fennec::Fennec;
use crate::flow::chat;
use crate::library;
use crate::store::now;
use crate::workspace::folders;

/// What the agent of a session is told, and the sheets it can read, for one turn.
pub struct Remembered {
    /// What it is told.
    told: String,
    /// Where the sheets are written, for as long as the turn lasts.
    sheets: TempDir,
}

impl Remembered {
    /// For the engine.
    pub fn given(&self) -> Remembers<'_> {
        Remembers {
            told: &self.told,
            sheets: self.sheets.path(),
        }
    }
}

/// What the user does with a fact the agent proposed.
#[derive(Debug, Deserialize)]
pub struct Decision {
    /// When the message that holds it was said.
    at: f64,
    /// The fact, as it was proposed.
    offer: String,
    /// What to keep of it, and where. Nothing when they do not want it.
    keep: Option<Kept>,
}

/// A fact in the words of the user.
#[derive(Debug, Deserialize)]
pub struct Kept {
    /// `me`, `project` or a subject.
    place: String,
    /// The fact.
    text: String,
}

/// A change in the settings.
#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Edit {
    /// Adds a fact.
    Add {
        /// Its sheet, as shown, or a new subject.
        place: String,
        /// The fact.
        text: String,
    },
    /// Changes the words of a fact.
    Amend {
        /// Which one.
        id: u64,
        /// Its words.
        text: String,
    },
    /// Puts a fact on another sheet.
    Move {
        /// Which one.
        id: u64,
        /// The sheet, as shown, or a new subject.
        place: String,
    },
    /// Forgets a fact.
    Forget {
        /// Which one.
        id: u64,
    },
    /// Forgets a whole sheet.
    ForgetSheet {
        /// Its name.
        name: String,
    },
    /// Says what a subject covers.
    Describe {
        /// Its name.
        name: String,
        /// What it covers.
        about: String,
    },
}

/// What the agent of a session is told. It stays the same from the first turn on: the model server would have to read the
/// whole session again. What is kept meanwhile counts for the next ones.
pub fn recall(app: &Fennec, c: &Conversation) -> Result<Remembered> {
    let memory = app.memory.read();
    let told = match &c.remembers {
        Some(told) => told.clone(),
        None => {
            let told = memory.told(project(app, &memory, c).as_deref());
            app.store
                .update(&c.id, |c| c.remembers = Some(told.clone()))?;
            told
        }
    };
    let sheets = tempfile::Builder::new()
        .prefix("fennec-memory-")
        .tempdir()?;
    for (name, text) in memory.files() {
        fs::write(sheets.path().join(name), text)?;
    }
    Ok(Remembered { told, sheets })
}

/// Keeps what an agent proposed, as the user corrected it, or drops it.
pub fn decide(app: &Fennec, id: &str, Decision { at, offer, keep }: &Decision) -> Result<()> {
    app.store.change(id, |c| {
        let Some(Kept { place, text }) = keep else {
            return Ok(c.decline(*at, offer)?);
        };
        let about = c.offer(*at, offer)?.about.clone();
        keep_in(app, c, place, &about, text)?;
        let offered = c.offer(*at, offer)?;
        (offered.place, offered.text) = (place.clone(), text.clone());
        offered.kept = true;
        Ok(())
    })
}

/// Keeps what the user typed after `/remember`, without the model.
pub fn remember(app: &Fennec, id: &str, typed: &str) -> Result<()> {
    app.store.change(id, |c| {
        c.at_rest()?;
        let (place, text) = app.memory.read().aimed(typed);
        let usual = if c.source.is_some() { PROJECT } else { ME };
        let sheet = keep_in(app, c, place.as_deref().unwrap_or(usual), "", text)?;
        let place = label(&sheet, |folder| shown(app, folder));
        let said = format!("Kept for your next sessions ({place}): {text}");
        c.say(Role::System, said, now());
        Ok(())
    })
}

/// Makes a change of the user.
pub fn edit(app: &Fennec, edit: Edit) -> Result<()> {
    let sheet = |place: String| match place.trim().strip_prefix("~/") {
        Some(rest) => app.config.home.join(rest).display().to_string(),
        None => place,
    };
    app.memory.change(|memory| {
        match edit {
            Edit::Add { place, text } => {
                let place = sheet(place);
                let folder = place.starts_with('/').then_some(place.as_str());
                let fact = Fact::new(text, now(), "");
                memory.keep(folder.map_or(&place, |_| PROJECT), folder, "", fact)?;
            }
            Edit::Amend { id, text } => memory.amend(id, &text)?,
            Edit::Move { id, place } => memory.put(id, &sheet(place))?,
            Edit::Forget { id } => memory.forget(id)?,
            Edit::ForgetSheet { name } => memory.forget_sheet(&name)?,
            Edit::Describe { name, about } => memory.describe(&name, &about)?,
        }
        Ok(())
    })
}

/// Starts a session that looks for what to keep in these ones, and gives which one it is. It proposes, as any other: the
/// user keeps what they want.
pub fn learn(app: &Arc<Fennec>, ids: &[String]) -> Result<String> {
    let sessions: Vec<_> = ids
        .iter()
        .map(|id| app.store.get(id))
        .collect::<Result<_>>()?;
    let words = learn::ask(&sessions)?;
    // What they say of their project goes on its sheet when they are all in it.
    let source = sessions[0].source.as_deref();
    let source = source.filter(|one| sessions.iter().all(|c| c.source.as_deref() == Some(*one)));
    let c = library::start(app, source.unwrap_or_default(), "", "")?;
    chat::take(app, &c.id, words, |_| Ok(()))?;
    Ok(c.id)
}

/// All that is kept, for the settings.
pub fn view(app: &Fennec) -> MemoryView {
    let title = |id: &str| app.store.get(id).ok().map(|c| c.title);
    MemoryView::of(&app.memory.read(), |folder| shown(app, folder), title)
}

/// Keeps a fact of a session. Gives the name of its sheet.
fn keep_in(app: &Fennec, c: &Conversation, place: &str, about: &str, text: &str) -> Result<String> {
    app.memory.change(|memory| {
        let project = project(app, memory, c);
        let fact = Fact::new(text, now(), &c.id);
        Ok(memory.keep(place, project.as_deref(), about, fact)?)
    })
}

/// The name of the sheet of the folder a session is in, when it is in one.
fn project(app: &Fennec, memory: &Memory, c: &Conversation) -> Option<String> {
    let source = Path::new(c.source.as_deref()?);
    let places = app.config.places().ok();
    let place = places.as_ref().and_then(|places| places.holding(source));
    let inside = source.ancestors().take_while(|path| Some(*path) != place);
    let repository = inside.into_iter().find(|path| path.join(".git").exists());
    let repository = repository.map(|path| path.display().to_string());
    Some(memory.project(&source.display().to_string(), repository.as_deref()))
}

/// A folder as the user reads it.
fn shown(app: &Fennec, folder: &str) -> String {
    folders::shown(Path::new(folder), &app.config.home)
}

impl Remembers<'_> {
    /// Where the sheets are shown to the agent: here, then there.
    pub fn inside(&self) -> (PathBuf, String) {
        (self.sheets.to_path_buf(), ROOT.into())
    }
}
