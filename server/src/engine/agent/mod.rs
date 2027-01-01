//! Agents that are programs of their own, with their own models and the user's own login. What they have in common is
//! here: each one only says how it is spoken to and what it says.

pub mod lend;
pub mod models;
pub mod session;
pub mod steps;
pub mod talk;

use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use fennec_core::view::models::Standing;

use crate::config::Config;
use crate::engine::agent::models::{Models, One};
use crate::engine::model::Runner;
use crate::models::listed::Served;

/// One of them, as it is now.
#[derive(Debug, Clone)]
pub struct Agent {
    /// What it is known by.
    pub id: &'static str,
    /// What the user calls it.
    pub name: &'static str,
    /// Whether it can work.
    pub standing: Standing,
    /// Its models. They stay known when it cannot work: another one never answers in the place of the chosen one.
    pub models: Vec<Served>,
}

/// What never changes of one of them.
#[derive(Debug)]
pub struct Who {
    /// What it is known by.
    pub id: &'static str,
    /// What the user calls it.
    pub name: &'static str,
    /// What runs the turns of its models.
    pub runner: Runner,
    /// The name of its folder among the ones of the agents.
    pub folder: &'static str,
    /// The file of its login, in its folder. Only whether it is there is ever looked at.
    pub login: &'static str,
}

/// The login of the user to one of them, and the models it opens.
#[derive(Debug)]
pub struct Account {
    /// Whose it is.
    who: &'static Who,
    /// The folder of its login, which is Fennec's: the one of the user's own sessions is left alone.
    home: PathBuf,
    /// Its models, as it said them.
    models: Models,
}

impl Account {
    /// Opens it. Nobody else of this machine can look in its folder.
    pub fn open(config: &Config, who: &'static Who) -> io::Result<Self> {
        let folder = config.data.join("agents");
        let home = folder.join(who.folder);
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&home)?;
        Ok(Self {
            who,
            home,
            models: Models::open(folder.join(format!("{}.json", who.folder)), who)?,
        })
    }

    /// Where the login is.
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Its models.
    pub fn models(&self) -> &Models {
        &self.models
    }

    /// Whether the user logged in.
    pub fn is_open(&self) -> bool {
        self.home.join(self.who.login).exists()
    }

    /// How the agent is, and what it offers. `program` is the one that is installed, by version, and `ask` asks it.
    pub fn agent(&self, program: Option<&Path>, ask: impl FnOnce() -> Option<Vec<One>>) -> Agent {
        let (standing, models) = match program {
            None => (Standing::Missing, self.models.left()),
            Some(_) if !self.is_open() => (Standing::LoggedOut, self.models.left()),
            Some(program) => (Standing::Ready, self.models.now(program, ask)),
        };
        Agent {
            id: self.who.id,
            name: self.who.name,
            standing,
            models,
        }
    }
}

/// A path as one word of a shell.
pub fn quoted(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', r"'\''"))
}
