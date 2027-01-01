//! What does the work: the engine, the model behind it, and the commands that prove a result.

pub mod agent;
pub mod claude;
pub mod codex;
mod commands;
pub mod engines;
pub mod model;
pub mod own;
pub mod process;
mod rules;
pub mod sandbox;

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use fennec_core::context::Part;
use fennec_core::conversation::Usage;
use fennec_core::mcp::Lent;
use fennec_engine::protocol::Report;
use serde_json::Value;

use crate::engine::agent::Agent;
use crate::engine::model::Model;
use crate::engine::sandbox::View;
use crate::stop::Stop;
use crate::workspace::skills::Found;

/// Who hears what the engine does. The answer to `Between` is what the user said meanwhile, the one to `Call` what
/// the tool gave; the rest has none.
pub type Hear<'a> = dyn FnMut(Report) -> Option<Value> + 'a;

/// What the user keeps from one session to the next, for an agent.
#[derive(Debug, Clone, Copy)]
pub struct Remembers<'a> {
    /// What it is told.
    pub told: &'a str,
    /// The folder of the sheets it can read.
    pub sheets: &'a Path,
}

/// One turn to ask of the engine.
#[derive(Debug, Clone, Copy)]
pub struct Ask<'a> {
    /// What to say. `None` to only have the conversation summed up.
    pub prompt: Option<&'a str>,
    /// The model that answers.
    pub model: &'a Model,
    /// How long it thinks, "" for its usual effort.
    pub effort: &'a str,
    /// How many tokens it holds, when that is known.
    pub context: Option<u64>,
    /// The model that makes pictures.
    pub painter: Option<&'a Model>,
    /// The folder it works in.
    pub work: &'a Path,
    /// Where it keeps its memory.
    pub memory: &'a Path,
    /// The session to go on with, a new one otherwise.
    pub session: Option<&'a str>,
    /// How much of it still holds, when the user went back.
    pub session_length: Option<u64>,
    /// What was said in it, for a session the engine does not know.
    pub past: Option<&'a str>,
    /// The files of the user that are too large to be in the folder.
    pub large: &'a [String],
    /// What the user asks of any agent in this project.
    pub guide: Option<&'a str>,
    /// The skills it can read. It is only told of the ones that are on.
    pub skills: &'a [Found],
    /// What the user kept from earlier sessions. `None` for an agent that is not told.
    pub remembers: Option<Remembers<'a>>,
    /// Tools it can ask for with `Call`.
    pub lent: &'a [Lent],
    /// It works on a copy, dropped afterwards.
    pub throwaway: bool,
    /// The pictures it made there for the user are kept all the same.
    pub keeps_pictures: bool,
    /// It may run commands.
    pub shell: bool,
    /// Longest time given.
    pub timeout: Duration,
}

impl<'a> Ask<'a> {
    /// The folder it works in, or a copy of it.
    pub fn view(&self) -> io::Result<View<'a>> {
        let view = View::open(self.work, self.throwaway)?;
        Ok(if self.keeps_pictures {
            view.keeping_pictures(self.work)
        } else {
            view
        })
    }

    /// What it can only read beside its folder: here, then there.
    pub fn shown(&self) -> Vec<(PathBuf, String)> {
        let skills = self.skills.iter().map(Found::inside);
        skills
            .chain(self.remembers.map(|one| one.inside()))
            .collect()
    }
}

/// What the engine answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// Its answer, or why there is none.
    pub text: Result<String, String>,
    /// The session it used, once it has one.
    pub session: Option<String>,
}

/// What a proof command said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checked {
    /// It ended well.
    pub passed: bool,
    /// The end of what it printed.
    pub output: String,
}

/// Everything Fennec asks of the outside to get work done. Tests put a script in its place.
pub trait Engine: Send + Sync {
    /// Runs one turn. `hear` hears what it does, as it happens.
    fn ask(&self, ask: &Ask<'_>, hear: &mut Hear, stop: &Stop) -> Reply;

    /// Runs a proof command on a copy of `work`.
    fn check(
        &self,
        command: &str,
        work: &Path,
        stop: &Stop,
        timeout: Duration,
    ) -> io::Result<Checked>;

    /// Runs the app of a folder on a copy, until it ends or is stopped.
    fn serve(
        &self,
        work: &Path,
        port: u16,
        on_line: &mut dyn FnMut(String),
        stop: &Stop,
    ) -> io::Result<()>;

    /// Tokens spent by the engine that keeps its memory here.
    fn usage(&self, memory: &Path, session: Option<&str>) -> Option<Usage>;

    /// What a session is made of, or this much of it. `None` when it is not known.
    fn makeup(&self, memory: &Path, session: &str, length: Option<u64>) -> Option<Vec<Part>>;

    /// How long a session is, to come back to it as it is now. `None` when it is not known.
    fn session_length(&self, memory: &Path, session: Option<&str>) -> Option<u64>;

    /// The agents that are programs of their own.
    fn agents(&self) -> Vec<Agent> {
        Vec::new()
    }

    /// Has one of them asked again what it offers, at the next look.
    fn look_again(&self, _agent: &str) {}

    /// The command that logs the user in to one of them, or out. `None` when it is not there.
    fn door(&self, _agent: &str, _comes_in: bool) -> Option<String> {
        None
    }
}
