//! The models there are, with what was learned of each, what the user set about them, and the last one they chose.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::sync::Mutex;

use fennec_core::mind::{Efforts, Known, Mind};
use fennec_core::view::mind::MindView;
use fennec_core::view::models::{ModelLine, ModelsView, ServerLine};
use fennec_core::view::pick::Pick;

use crate::config::Config;
use crate::engine::model::{Model, Status};
use crate::error::{ApiError, Result};
use crate::kept::Kept;
use crate::models::chosen::{self, Chosen, Edit, Given};
use crate::models::efforts;
use crate::models::listed::Served;
use crate::models::servers::Servers;
use crate::store::lock;

/// Everything Fennec knows of the models.
pub struct Shelf {
    /// What the environment decides.
    config: Config,
    /// What the user set.
    chosen: Kept<Chosen>,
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
            config: config.clone(),
            chosen: Kept::open(config.data.join("models.json"))?,
            servers: Servers::default(),
            seen: Kept::open(config.data.join("efforts.json"))?,
            asked: Mutex::default(),
            last: Kept::open(config.data.join("mind.json"))?,
        })
    }

    /// Every model that can be talked to.
    // ponytail: read at each look, one local request of 2 ms by server; keep it a second if pages ever get slow
    pub fn list(&self) -> Vec<Served> {
        let mut served = self.all();
        served.retain(|one| one.talks);
        for one in &mut served {
            one.known.efforts = self.efforts(one);
        }
        served
    }

    /// What the user reads of them.
    pub fn known(&self) -> Vec<Known> {
        self.list().into_iter().map(|one| one.known).collect()
    }

    /// The model that answers for a choice.
    pub fn answering(&self, mind: &Mind) -> Option<Served> {
        let mut served = self.all();
        served.retain(|one| one.talks);
        let known: Vec<_> = served.iter().map(|one| one.known.clone()).collect();
        let id = &mind.of(&known)?.id;
        let at = served.iter().position(|one| one.known.id == *id)?;
        Some(served.swap_remove(at))
    }

    /// What its server says of it.
    pub fn status(&self, mind: &Mind) -> Status {
        let answering = self.answering(mind);
        answering.map_or_else(Status::default, |one| self.told(&one.model))
    }

    /// How many tokens a model holds.
    pub fn context(&self, model: &Model) -> Option<u64> {
        self.told(model).context
    }

    /// The model that makes pictures: one that is loaded, else one that can be.
    pub fn drawing(&self) -> Option<Model> {
        let mut models = self.all();
        models.retain(|one| one.draws);
        let up = models.iter().position(|one| one.known.up);
        (!models.is_empty()).then(|| models.swap_remove(up.unwrap_or(0)).model)
    }

    /// A session chose its model: new ones start with it, unless the user keeps that apart.
    pub fn follow(&self, mind: Mind) -> Result<()> {
        if self.chosen.read().apart {
            return Ok(());
        }
        self.last.change(|last| {
            *last = mind;
            Ok(())
        })
    }

    /// Changes a setting. One model at least stays offered.
    pub fn edit(&self, edit: Edit) -> Result<()> {
        if let Edit::Offer { id, on: false } = &edit
            && !self.known().iter().any(|one| !one.hidden && one.id != *id)
        {
            return Err(ApiError::busy("One model must stay offered"));
        }
        self.chosen.change(|chosen| chosen.edit(edit, &self.config))
    }

    /// The settings, as the page shows them.
    pub fn view(&self) -> ModelsView {
        let (chosen, given) = (self.chosen.read(), self.given());
        // First: they are what asks the servers.
        let (all, known) = (self.all(), self.known());
        let picture = |one: &Served| {
            let on = one.known.id == given.image_model;
            Pick::new(&one.known.id, &one.known.label, on)
        };
        let usual = Pick::new("", "The one its server names", given.image_model.is_empty());
        ModelsView {
            start: MindView::of_session(&self.last.read(), &known),
            apart: chosen.apart,
            servers: given
                .servers
                .iter()
                .map(|url| ServerLine::of(url.clone(), self.servers.gives(url)))
                .collect(),
            models: known.iter().map(ModelLine::of).collect(),
            pictures: std::iter::once(usual)
                .chain(all.iter().map(picture))
                .collect(),
            context: given.context,
            fixed: chosen::fixed(&self.config),
        }
    }

    /// What counts now.
    fn given(&self) -> Given {
        Given::of(&self.config, &self.chosen.read())
    }

    /// Every model the servers give.
    fn all(&self) -> Vec<Served> {
        let hidden = self.chosen.read().hidden;
        let mut served = self.servers.models(&self.given());
        for one in &mut served {
            one.known.hidden = hidden.contains(&one.known.id);
        }
        served
    }

    /// What the server of a model says of it, completed by the settings.
    fn told(&self, model: &Model) -> Status {
        let status = model.status();
        let context = status.context.or(self.given().context);
        status.holding(context)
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
