//! The models of an agent. Fennec has no list of its own: the program says which ones the user's plan has.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use fennec_core::mind::{Efforts, Known};
use serde::{Deserialize, Serialize};

use crate::engine::agent::Who;
use crate::engine::model::Model;
use crate::kept::Kept;
use crate::models::listed::Served;
use crate::store::lock;

/// How long it is left alone when it told no model.
const LEFT_ALONE: Duration = Duration::from_secs(60);

/// Its models, with what was learned of each.
#[derive(Debug)]
pub struct Models {
    /// Whose they are.
    who: &'static Who,
    /// What it said last.
    seen: Kept<Seen>,
    /// When it last told nothing.
    silent: Mutex<Option<Instant>>,
}

/// What is kept of what it said.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Seen {
    /// The program that said it: another version can have other models. Empty to ask again.
    program: PathBuf,
    /// The models, in its order.
    models: Vec<One>,
    /// How many tokens each one holds, by name: only known once it answered.
    #[serde(default)]
    windows: BTreeMap<String, u64>,
}

/// One model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct One {
    /// What the program takes for it.
    pub id: String,
    /// What it calls it.
    pub label: String,
    /// How long it can think.
    pub levels: Vec<String>,
    /// How long it thinks when nothing is asked, "" when it does not say.
    #[serde(default)]
    pub usual: String,
}

impl Models {
    /// Opens what was kept.
    pub fn open(path: PathBuf, who: &'static Who) -> io::Result<Self> {
        Ok(Self {
            who,
            seen: Kept::open(path)?,
            silent: Mutex::default(),
        })
    }

    /// The ones there are, for a program that can work. `ask` asks it, which takes a second: once by version and by login.
    pub fn now(&self, program: &Path, ask: impl FnOnce() -> Option<Vec<One>>) -> Vec<Served> {
        // Held while it is asked: several pages would start it as many times.
        let mut silent = lock(&self.silent);
        let alone = silent.is_some_and(|since| since.elapsed() < LEFT_ALONE);
        if self.seen.read().program != program && !alone {
            let mut models = ask().unwrap_or_default();
            // Each name goes among the arguments of the program later.
            models.retain(|one| !one.id.is_empty() && !one.id.starts_with('-'));
            *silent = models.is_empty().then(Instant::now);
            if !models.is_empty() {
                // One that is not written is asked again at the next start.
                let _ = self.seen.change(|seen| {
                    (seen.program, seen.models) = (program.into(), models);
                    Ok(())
                });
            }
        }
        self.served(true)
    }

    /// The ones there were, for a program that cannot work. Once it can again, it is asked again.
    pub fn left(&self) -> Vec<Served> {
        self.forget();
        self.served(false)
    }

    /// Has it asked again at the next look.
    pub fn forget(&self) {
        *lock(&self.silent) = None;
        let _ = self.seen.change(|seen| {
            seen.program = PathBuf::new();
            Ok(())
        });
    }

    /// A model told how many tokens it holds.
    pub fn learn(&self, id: &str, holds: u64) {
        let _ = self.seen.change(|seen| {
            seen.windows.insert(id.into(), holds);
            Ok(())
        });
    }

    /// The models as the rest of Fennec knows them.
    fn served(&self, can_work: bool) -> Vec<Served> {
        let seen = self.seen.read();
        let served = seen.models.into_iter().map(|one| Served {
            model: Model {
                holds: seen.windows.get(&one.id).copied(),
                id: one.id.clone(),
                away: true,
                sees: Some(true),
                runner: self.who.runner,
                ..Model::default()
            },
            known: Known {
                id: format!("{}/{}", self.who.id, one.id),
                label: one.label,
                efforts: Efforts {
                    levels: one.levels,
                    usual: one.usual,
                },
                up: can_work,
                hidden: !can_work,
                from: self.who.name.into(),
                agent: true,
                away: true,
                locked: !can_work,
            },
            talks: true,
            draws: false,
        });
        served.collect()
    }
}
