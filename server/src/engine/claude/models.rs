//! The models of Claude Code. Fennec has no list of its own: the program says which ones the user's plan has.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use fennec_core::mind::{Efforts, Known};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::engine::claude::session::blocks;
use crate::engine::claude::{ID, NAME};
use crate::engine::model::{Model, Runner};
use crate::kept::Kept;
use crate::models::listed::Served;
use crate::store::lock;

/// How long it is left alone when it told no model.
const LEFT_ALONE: Duration = Duration::from_secs(60);
/// The choice of the program itself: each of the others says more.
const DEFAULT: &str = "default";

/// Its models, with what was learned of each.
#[derive(Debug)]
pub struct Models {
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
struct One {
    /// What the program takes for it.
    id: String,
    /// What it calls it.
    label: String,
    /// How long it can think.
    levels: Vec<String>,
}

impl Models {
    /// Opens what was kept.
    pub fn open(path: PathBuf) -> io::Result<Self> {
        Ok(Self {
            seen: Kept::open(path)?,
            silent: Mutex::default(),
        })
    }

    /// The ones there are, for a program that can work. `ask` asks it, which takes a second: once by version and by login.
    pub fn now(&self, program: &Path, ask: impl FnOnce() -> Option<Value>) -> Vec<Served> {
        // Held while it is asked: several pages would start it as many times.
        let mut silent = lock(&self.silent);
        let alone = silent.is_some_and(|since| since.elapsed() < LEFT_ALONE);
        if self.seen.read().program != program && !alone {
            let models = ask().map(|answer| read(&answer)).unwrap_or_default();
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
                runner: Runner::Claude,
                ..Model::default()
            },
            known: Known {
                id: format!("{ID}/{}", one.id),
                label: one.label,
                efforts: Efforts {
                    levels: one.levels,
                    usual: String::new(),
                },
                up: can_work,
                hidden: !can_work,
                from: NAME.into(),
                away: true,
                locked: !can_work,
            },
            talks: true,
            draws: false,
        });
        served.collect()
    }
}

/// Reads the models in what the program answers to a greeting. Each name goes among its arguments later.
fn read(answer: &Value) -> Vec<One> {
    let fits = |id: &&str| !id.is_empty() && !id.starts_with('-') && *id != DEFAULT;
    let one = |line: &Value| {
        let id = line["value"].as_str().filter(fits)?;
        let levels = blocks(&line["supportedEffortLevels"]).filter_map(Value::as_str);
        Some(One {
            id: id.into(),
            label: line["displayName"].as_str().unwrap_or(id).into(),
            levels: levels.map(Into::into).collect(),
        })
    };
    blocks(&answer["models"]).filter_map(one).collect()
}
