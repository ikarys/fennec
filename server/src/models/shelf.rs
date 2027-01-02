//! The models there are, with what was learned of each, what the user set about them, and the last one they chose.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::sync::{Arc, Mutex};

use fennec_core::mind::{Efforts, Known, Mind};
use fennec_core::view::mind::MindView;
use fennec_core::view::models::{self, AgentLine, ModelLine, ModelsView, ServerLine};
use fennec_core::view::pick::Pick;

use crate::config::Config;
use crate::engine::Engine;
use crate::engine::agent::Agent;
use crate::engine::model::{Model, Runner, Status};
use crate::error::{ApiError, Result};
use crate::kept::Kept;
use crate::models::chosen::{self, Chosen, Given};
use crate::models::edit::Edit;
use crate::models::efforts;
use crate::models::listed::Served;
use crate::models::provider::Provider;
use crate::models::relay::Relay;
use crate::models::servers::{self, Servers, Shown};
use crate::store::lock;

/// Everything Fennec knows of the models.
pub struct Shelf {
    /// What the environment decides.
    config: Config,
    /// What the user set.
    chosen: Kept<Chosen>,
    /// Where they are.
    servers: Servers,
    /// What knows the agents that are programs of their own.
    engine: Arc<dyn Engine>,
    /// The efforts of each one, by name: a model that is not loaded cannot always tell.
    seen: Kept<BTreeMap<String, Efforts>>,
    /// The ones asked since the start: a model can be replaced under the same name.
    asked: Mutex<BTreeSet<String>>,
    /// What a new session starts with.
    pub last: Kept<Mind>,
    /// How the agent reaches the ones that have a key.
    pub relay: Relay,
}

impl Shelf {
    /// Opens what was kept.
    pub fn open(config: &Config, engine: Arc<dyn Engine>) -> io::Result<Self> {
        Ok(Self {
            config: config.clone(),
            chosen: Kept::open(config.data.join("models.json"))?,
            servers: Servers::default(),
            engine,
            seen: Kept::open(config.data.join("efforts.json"))?,
            asked: Mutex::default(),
            last: Kept::open(config.data.join("mind.json"))?,
            relay: Relay::new(config.port),
        })
    }

    /// Every model that can be talked to.
    // ponytail: read at each look, one local request of 2 ms by server; keep it a second if pages ever get slow
    pub fn list(&self) -> Vec<Served> {
        self.talking(self.all())
    }

    /// The ones that can be talked to, with how long they can think.
    fn talking(&self, mut served: Vec<Served>) -> Vec<Served> {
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

    /// The model that makes pictures: one that can start from a picture, else one that cannot; loaded rather than not. One
    /// of the Internet only does when the user says so.
    pub fn drawing(&self) -> Option<Model> {
        let chosen = self.given().image_model;
        let mut models = self.all();
        models.retain(|one| one.draws && (!one.known.away || one.known.id == chosen));
        painter(models)
    }

    /// What makes a task ready for an agent, and whether the user picked it for that: it is else what new sessions start
    /// with. It may no longer be there.
    pub fn refining(&self) -> (Mind, bool) {
        let own = self.chosen.read().refine;
        let picked = !own.model.is_empty();
        (if picked { own } else { self.last.read() }, picked)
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
    pub fn edit(&self, mut edit: Edit) -> Result<()> {
        let agents = self.engine.agents();
        let of_agent = |url: &str| agents.iter().any(|agent| agent.id == url);
        if let Edit::Offer { id, on: false, .. } = &edit
            && !self.known().iter().any(|one| !one.hidden && one.id != *id)
        {
            return Err(ApiError::busy("One model must stay offered"));
        }
        if let Edit::Offer { url, .. } = &mut edit
            && of_agent(url)
        {
            // No server has it: the user takes it out by its name alone.
            url.clear();
        }
        if let Edit::Look { url } = &edit {
            if of_agent(url) {
                self.engine.look_again(url);
                return Ok(());
            }
            self.servers.ask_again(url);
        }
        if let Edit::Refine(change) = &edit {
            let known = self.known();
            return self
                .chosen
                .change(|chosen| Ok(chosen.refine.change(change, &known)?));
        }
        self.chosen.change(|chosen| edit.make(chosen, &self.config))
    }

    /// The settings, as the page shows them.
    pub fn view(&self) -> ModelsView {
        let (chosen, given) = (self.chosen.read(), self.given());
        let shown = self.shown();
        let agents = self.agents();
        let mut all = servers::together(&shown);
        let theirs = agents.iter().flat_map(|agent| agent.models.clone());
        // The ones of the Internet can be hundreds: only the ones that are offered count.
        let known: Vec<_> = self
            .talking(all.iter().cloned().chain(theirs).collect())
            .into_iter()
            .map(|one| one.known)
            .collect();
        all.retain(|one| !one.known.away || !one.known.hidden);
        let picture = |one: &Served| {
            let on = one.known.id == chosen.image_model;
            Pick::new(&one.known.id, one.known.title(), on)
        };
        let addresses: Vec<_> = given.servers.iter().map(|one| one.url.as_str()).collect();
        let started = self.config.image_model.as_str();
        let name = all.iter().find(|one| one.known.id == started);
        let name = name.map(|one| one.known.title());
        let usual = models::usual_pictures(started, name.as_deref());
        let usual = Pick::new("", usual, chosen.image_model.is_empty());
        ModelsView {
            start: MindView::of_session(&self.last.read(), &known),
            apart: chosen.apart,
            refine: MindView::of_refine(&chosen.refine, &known),
            servers: self.lines(&given.servers, &shown),
            agents: agents.into_iter().map(agent_line).collect(),
            public: models::public(&addresses),
            pictures: std::iter::once(usual)
                .chain(all.iter().map(picture))
                .collect(),
            context: chosen.context,
            usual_context: models::usual_context(self.config.context),
        }
    }

    /// The servers with their models, as the page shows them.
    fn lines(&self, servers: &[Provider], shown: &[Shown]) -> Vec<ServerLine> {
        let givers = servers::givers(shown);
        let line = |(at, (server, gives)): (usize, (&Provider, &Shown))| {
            let model = |one: &Served| {
                let known = &one.known;
                let giver = givers.get(known.id.as_str()).copied().unwrap_or(at);
                let other = (giver != at && !known.hidden).then(|| servers[giver].title());
                let own = server.models.get(&known.id).cloned().unwrap_or_default();
                let mut line = ModelLine::of(known, other.unwrap_or_default());
                if own.added && other.is_none() {
                    line.standing = "Added by hand".into();
                }
                ModelLine {
                    added: own.added,
                    named: own.label,
                    tokens: own.tokens,
                    holds: one.model.holds,
                    ..line
                }
            };
            let (by, kept) = server.key.told();
            let line = ServerLine {
                url: server.url.clone(),
                name: server.name.clone(),
                standing: String::new(),
                trouble: false,
                by,
                kept,
                fixed: chosen::held(&self.config, &server.url),
                models: gives
                    .models
                    .iter()
                    .filter(|one| one.talks)
                    .map(model)
                    .collect(),
            };
            line.standing(gives.trouble)
        };
        servers.iter().zip(shown).enumerate().map(line).collect()
    }

    /// What counts now.
    fn given(&self) -> Given {
        Given::of(&self.config, &self.chosen.read())
    }

    /// What each server gives.
    fn shown(&self) -> Vec<Shown> {
        self.servers
            .shown(&self.given(), &self.chosen.read().hidden)
    }

    /// Every model the servers give, once each.
    fn all(&self) -> Vec<Served> {
        let mut all = servers::together(&self.shown());
        all.extend(self.agents().into_iter().flat_map(|agent| agent.models));
        all
    }

    /// The agents that are programs of their own, without the models the user took out.
    fn agents(&self) -> Vec<Agent> {
        let (mut agents, hidden) = (self.engine.agents(), self.chosen.read().hidden);
        for one in agents.iter_mut().flat_map(|agent| &mut agent.models) {
            one.known.hidden |= hidden.contains(&one.known.id);
        }
        agents
    }

    /// What the server of a model says of it, completed by the settings.
    fn told(&self, model: &Model) -> Status {
        let status = model.status();
        if model.runner != Runner::Own {
            return status;
        }
        let context = status.context.or(self.given().context);
        status.holding(context)
    }

    /// The efforts of a model: the ones its server tells, else asked once it is loaded, and remembered for when it is not.
    /// One that is not offered is not asked: a provider can have hundreds.
    fn efforts(&self, one: &Served) -> Efforts {
        let (name, told) = (&one.known.id, &one.known.efforts);
        if one.known.away {
            // There is no template to read there.
            return told.clone();
        }
        let seen = self.seen.read().get(name).cloned().unwrap_or_default();
        let read = if !told.levels.is_empty() {
            Some(told.clone())
        } else if one.known.up && !one.known.hidden && !lock(&self.asked).contains(name) {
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

/// An agent with its models, as the page shows it.
fn agent_line(agent: Agent) -> AgentLine {
    let line = |one: &Served| ModelLine {
        holds: one.model.holds,
        ..ModelLine::of(&one.known, "")
    };
    let models = agent.models.iter().map(line).collect();
    AgentLine::new(agent.id, agent.name, agent.standing, models)
}

/// The best of these models that make pictures, the first one when they are alike.
fn painter(models: Vec<Served>) -> Option<Model> {
    let rank = |one: &Served| (one.model.sees != Some(true), !one.known.up);
    models.into_iter().min_by_key(rank).map(|one| one.model)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::models::listed;

    #[test]
    fn pictures_are_made_by_a_model_that_can_change_one() {
        let model = |id: &str, takes: &str, state: &str| {
            let line = json!({
                "id": id, "status": { "value": state },
                "architecture": { "input_modalities": ["text", takes], "output_modalities": ["image"] },
            });
            listed::read("http://here/v1", &line).unwrap()
        };
        let first = |models: &[Served]| painter(models.to_vec()).map(|one| one.id);
        let (words, other) = (
            model("words", "text", "loaded"),
            model("other", "text", "unloaded"),
        );
        let (klein, late) = (
            model("klein", "image", "unloaded"),
            model("late", "image", "loaded"),
        );
        assert_eq!(first(&[words.clone(), klein.clone()]).unwrap(), "klein");
        assert_eq!(first(&[klein.clone(), late]).unwrap(), "late");
        assert_eq!(first(&[other, words]).unwrap(), "words");
        assert!(first(&[]).is_none());
    }
}
