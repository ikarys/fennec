//! The models there are, with what was learned of each, and the last one the user chose.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::sync::Mutex;

use fennec_core::mind::{Efforts, Known, Mind};

use crate::config::Config;
use crate::engine::model::Status;
use crate::kept::Kept;
use crate::models::efforts;
use crate::models::listed::Served;
use crate::models::servers::Servers;
use crate::store::lock;

/// Everything Fennec knows of the models.
pub struct Shelf {
    /// Where they are.
    servers: Servers,
    /// The efforts of each one, by name: a model that is not loaded cannot always tell.
    seen: Kept<BTreeMap<String, Efforts>>,
    /// The ones asked since the start: a model can be replaced under the same name.
    asked: Mutex<BTreeSet<String>>,
    /// What a new session starts with.
    pub last: Kept<Mind>,
}

impl Shelf {
    /// Opens what was kept.
    pub fn open(config: &Config) -> io::Result<Self> {
        Ok(Self {
            servers: Servers::new(config),
            seen: Kept::open(config.data.join("efforts.json"))?,
            asked: Mutex::default(),
            last: Kept::open(config.data.join("mind.json"))?,
        })
    }

    /// Every model that can be talked to.
    // ponytail: read at each look, one local request of 2 ms by server; keep it a second if pages ever get slow
    pub fn list(&self) -> Vec<Served> {
        let mut served = self.servers.talking();
        for one in &mut served {
            one.known.efforts = self.efforts(one);
        }
        served
    }

    /// What the user reads of them.
    pub fn known(&self) -> Vec<Known> {
        self.list().into_iter().map(|one| one.known).collect()
    }

    /// The model that answers when none is chosen.
    pub fn answering(&self) -> Option<Served> {
        let mut served = self.servers.talking();
        let known: Vec<_> = served.iter().map(|one| one.known.clone()).collect();
        let id = &Mind::default().of(&known)?.id;
        let at = served.iter().position(|one| one.known.id == *id)?;
        Some(served.swap_remove(at))
    }

    /// What its server says of it.
    pub fn status(&self) -> Status {
        let answering = self.answering();
        answering.map_or_else(Status::default, |one| self.servers.status(&one.model))
    }

    /// The efforts of a model: the ones its server tells, else asked once it is loaded, and remembered for when it is not.
    fn efforts(&self, one: &Served) -> Efforts {
        let (name, told) = (&one.known.id, &one.known.efforts);
        let seen = self.seen.read().get(name).cloned().unwrap_or_default();
        let read = if !told.levels.is_empty() {
            Some(told.clone())
        } else if one.known.up && !lock(&self.asked).contains(name) {
            efforts::read(&one.model)
        } else {
            None
        };
        let Some(read) = read else {
            return seen;
        };
        lock(&self.asked).insert(name.clone());
        if read != seen {
            // One that is not written is asked again at the next start.
            let _ = self.seen.change(|seen| {
                seen.insert(name.clone(), read.clone());
                Ok(())
            });
        }
        read
    }
}
