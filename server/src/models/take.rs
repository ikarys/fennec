//! Gets the model a turn needs: reserved, loaded, and answering.

use std::time::Duration;

use fennec_core::mind::Mind;
use fennec_core::text::shorten;

use crate::engine::model::Model;
use crate::error::Result;
use crate::fennec::Fennec;
use crate::models::hominfer::{Lease, Served, Stage};
use crate::stop::Stop;
use crate::store::now;

/// Time between two looks at a model that does not answer.
const RETRY: Duration = Duration::from_secs(10);
/// Time between two looks at a model that loads.
const LOOK: Duration = Duration::from_millis(500);
/// Longest name Hominfer shows of who uses a model.
const HOLDER_WIDTH: usize = 100;
/// What a turn that was stopped answers.
const STOPPED: &str = "stopped";

/// A model for one turn. It is given back when dropped.
#[derive(Debug)]
pub struct Taken {
    /// How it is reached.
    pub model: Model,
    /// The effort to ask, "" for its usual one.
    pub effort: String,
    /// What keeps it loaded, when Hominfer does.
    _lease: Option<Lease>,
}

/// Waits for the model of a conversation. `Err` when there is none: stopped meanwhile, or it cannot be loaded.
pub fn take(app: &Fennec, id: &str) -> Result<std::result::Result<Taken, String>> {
    let mind = app.store.get(id)?.thinks_with().clone();
    let (stop, since) = (app.store.stop(id)?, now());
    let mut wait = Wait {
        app,
        id,
        stop: &stop,
        said: String::new(),
    };
    let taken = wait.model(&mind)?;
    if !wait.said.is_empty() {
        app.store.update(id, |c| {
            c.activity = "Working on it".into();
            // It did nothing meanwhile: this is not taken from its time.
            c.job.iter_mut().for_each(|job| job.since += now() - since);
        })?;
    }
    Ok(taken)
}

/// A conversation that waits for its model.
struct Wait<'a> {
    /// The program.
    app: &'a Fennec,
    /// The conversation.
    id: &'a str,
    /// Asked to stop.
    stop: &'a Stop,
    /// What its page says of it, "" when it did not have to wait.
    said: String,
}

impl Wait<'_> {
    /// Takes the model, however long it needs.
    fn model(&mut self, mind: &Mind) -> Result<std::result::Result<Taken, String>> {
        loop {
            let served = self.wanted(mind);
            let managed = served.as_ref().filter(|one| one.managed);
            let lease = match managed.map(|one| self.reserve(one)).transpose()? {
                Some(Err(why)) => return Ok(Err(why)),
                Some(Ok(lease)) => lease,
                None => None,
            };
            let model = served.as_ref().map(|one| one.model.clone());
            let model = model.unwrap_or_else(|| self.app.models.answering());
            // Without its reservation, what answers there may be another model.
            let reserved = lease.is_some() || !served.as_ref().is_some_and(|one| one.managed);
            if reserved && self.app.engine.reachable(&model) {
                // Only now: a model that was just loaded tells what it accepts.
                let efforts = served.map(|one| Served { ready: true, ..one });
                let efforts = efforts.map(|one| self.app.models.efforts(&one));
                return Ok(Ok(Taken {
                    effort: mind.effort_for(&efforts.unwrap_or_default()).into(),
                    model,
                    _lease: lease.map(Lease::keep),
                }));
            }
            drop(lease);
            self.say("Model unreachable, resuming as soon as it is back")?;
            if self.stop.wait(RETRY) {
                return Ok(Err(STOPPED.into()));
            }
        }
    }

    /// The model it stands for now.
    fn wanted(&self, mind: &Mind) -> Option<Served> {
        let listed = self.app.models.list();
        let known: Vec<_> = listed.iter().map(|one| one.known.clone()).collect();
        let id = &mind.of(&known)?.id;
        listed.into_iter().find(|one| one.known.id == *id)
    }

    /// Reserves a model and waits until it is loaded. `None` when Hominfer left meanwhile.
    fn reserve(&mut self, one: &Served) -> Result<std::result::Result<Option<Lease>, String>> {
        let label = &one.known.label;
        let failed = |why: &str| Ok(Err(format!("{label} could not be loaded: {why}")));
        let holder = format!("Fennec: {}", self.app.store.get(self.id)?.title);
        let holder = shorten(&holder, HOLDER_WIDTH);
        let lease = match self.app.models.hominfer.reserve(&one.known.id, &holder) {
            None => return Ok(Ok(None)),
            Some(Err(why)) => return failed(&why),
            Some(Ok(lease)) => lease,
        };
        loop {
            match lease.look() {
                None => return Ok(Ok(None)),
                Some(Stage::Ready) => return Ok(Ok(Some(lease))),
                Some(Stage::Failed(why)) => return failed(&why),
                Some(Stage::Loading) => self.say(&format!("Loading {label}"))?,
                Some(Stage::Waiting) => {
                    self.say(&format!("Waiting for the graphics card, to load {label}"))?;
                }
            }
            if self.stop.wait(LOOK) {
                return Ok(Err(STOPPED.into()));
            }
        }
    }

    /// Says on the page what it waits for.
    fn say(&mut self, what: &str) -> Result<()> {
        if self.said != what {
            self.said = what.into();
            self.app
                .store
                .update(self.id, |c| c.activity.clone_from(&self.said))?;
        }
        Ok(())
    }
}
