//! The models there are, with what was learned of each, and the last one the user chose.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::sync::{Arc, Mutex};

use fennec_core::mind::{Efforts, Known, Mind};

use crate::config::Config;
use crate::engine::Engine;
use crate::engine::model::Model;
use crate::kept::Kept;
use crate::models::efforts;
use crate::models::hominfer::{Hominfer, Served};
use crate::store::lock;

/// Everything Fennec knows of the models.
pub struct Shelf {
    /// Tells whether a server started by other means answers.
    engine: Arc<dyn Engine>,
    /// Loads and stops them, when it runs.
    pub hominfer: Hominfer,
    /// The address looked at without it.
    fallback: Model,
    /// The efforts of each one, by name: a model that is not loaded cannot tell.
    seen: Kept<BTreeMap<String, Efforts>>,
    /// The ones asked since the start: a model can be replaced under the same name.
    asked: Mutex<BTreeSet<String>>,
    /// What a new session starts with.
    pub last: Kept<Mind>,
}

impl Shelf {
    /// Opens what was kept.
    pub fn open(config: &Config, engine: Arc<dyn Engine>) -> io::Result<Self> {
        Ok(Self {
            engine,
            hominfer: Hominfer(config.hominfer.trim_end_matches('/').into()),
            fallback: config.model.clone(),
            seen: Kept::open(config.data.join("efforts.json"))?,
            asked: Mutex::default(),
            last: Kept::open(config.data.join("mind.json"))?,
        })
    }

    /// Every model that can be used now: the ones of Hominfer, else the one that answers.
    // ponytail: read at each look, two local requests of 2 ms; keep it a second if pages ever get slow
    pub fn list(&self) -> Vec<Served> {
        let listed = self.hominfer.list().filter(|listed| !listed.is_empty());
        let mut served = listed.unwrap_or_else(|| self.alone().into_iter().collect());
        for one in &mut served {
            one.known.efforts = self.efforts(one);
        }
        served
    }

    /// What the user reads of them.
    pub fn known(&self) -> Vec<Known> {
        self.list().into_iter().map(|one| one.known).collect()
    }

    /// The model that answers now, or the one that should.
    pub fn answering(&self) -> Model {
        let mut listed = self.hominfer.list().unwrap_or_default().into_iter();
        let ready = listed.find(|one| one.ready);
        ready.map_or_else(|| self.fallback.clone(), |one| one.model)
    }

    /// The only model there is without Hominfer.
    fn alone(&self) -> Option<Served> {
        let status = self.engine.status(&self.fallback);
        // A server with one model answers whatever the name.
        let known = status.served.iter().find(|name| **name == status.model);
        let label = known.or(status.served.first()).unwrap_or(&status.model);
        status.reachable.then(|| Served {
            known: Known {
                id: self.fallback.id.clone(),
                label: label.clone(),
                up: true,
                ..Known::default()
            },
            model: self.fallback.clone(),
            ready: true,
            managed: false,
        })
    }

    /// The efforts of a model: asked once it is loaded, remembered for when it is not.
    pub fn efforts(&self, one: &Served) -> Efforts {
        let name = &one.known.label;
        let asked = lock(&self.asked).contains(name);
        if one.ready
            && !asked
            && let Some(read) = efforts::read(&one.model)
        {
            lock(&self.asked).insert(name.clone());
            // One that is not written is asked again at the next start.
            let _ = self.seen.change(|seen| {
                seen.insert(name.clone(), read.clone());
                Ok(())
            });
            return read;
        }
        self.seen.read().get(name).cloned().unwrap_or_default()
    }
}
