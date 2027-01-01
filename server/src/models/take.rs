//! Gets the model a turn needs: loaded, and answering.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use fennec_core::mind::Mind;
use fennec_core::view::mind::locked;

use crate::engine::model::Model;
use crate::error::Result;
use crate::fennec::Fennec;
use crate::models::listed::Served;
use crate::stop::Stop;
use crate::store::now;

/// Time between two looks at a model that does not answer.
const RETRY: Duration = Duration::from_secs(10);
/// Time between two looks at whether the user still wants a model that loads.
const LOOK: Duration = Duration::from_millis(200);
/// What a turn that was stopped answers.
const STOPPED: &str = "stopped";

/// A model for one turn.
#[derive(Debug)]
pub struct Taken {
    /// How it is reached.
    pub model: Model,
    /// The effort to ask, "" for its usual one.
    pub effort: String,
    /// What signs its work, as `tool:model`.
    pub author: String,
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

/// The name of who works with a model, then the one of the model on its server.
fn author(one: &Served) -> String {
    let tool = match one.known.worker() {
        "" => "Fennec",
        worker => worker,
    };
    format!("{tool}:{}", one.model.id)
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

/// How the loading of a model ended.
enum Loaded {
    /// It answers.
    Yes,
    /// It cannot be, and why.
    No(String),
    /// Its server is not there.
    Nobody,
}

impl Wait<'_> {
    /// Takes the model, however long it needs.
    fn model(&mut self, mind: &Mind) -> Result<std::result::Result<Taken, String>> {
        loop {
            if let Some(one) = self.wanted(mind) {
                let loaded = if one.known.up {
                    Loaded::Yes
                } else if one.known.locked {
                    // Waiting changes nothing: only the user can log in.
                    Loaded::No(locked(&one.known))
                } else {
                    self.load(&one)?
                };
                match loaded {
                    Loaded::Yes => {
                        // Looked at again: a model that was just loaded tells what it accepts.
                        let now = self.wanted(mind);
                        let one = now.filter(|now| now.model.is(&one.model)).unwrap_or(one);
                        return Ok(Ok(Taken {
                            effort: mind.effort_for(&one.known.efforts).into(),
                            author: author(&one),
                            model: one.model,
                        }));
                    }
                    Loaded::No(why) => return Ok(Err(why)),
                    Loaded::Nobody => {}
                }
            }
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

    /// Has its server load a model, and waits for it.
    fn load(&mut self, one: &Served) -> Result<Loaded> {
        if !one.model.reachable() {
            return Ok(Loaded::Nobody);
        }
        let label = &one.known.label;
        self.say(&format!("Loading {label}"))?;
        let (model, (tell, told)) = (one.model.clone(), mpsc::channel());
        // Given up, it ends with the request: no server has a way to stop a loading that all the others know.
        thread::spawn(move || tell.send(model.load()));
        loop {
            match told.recv_timeout(LOOK) {
                Ok(Some(Ok(()))) => return Ok(Loaded::Yes),
                Ok(Some(Err(why))) => {
                    return Ok(Loaded::No(format!("{label} could not be loaded: {why}")));
                }
                Ok(None) | Err(RecvTimeoutError::Disconnected) => return Ok(Loaded::Nobody),
                Err(RecvTimeoutError::Timeout) if self.stop.is_set() => {
                    return Ok(Loaded::No(STOPPED.into()));
                }
                Err(RecvTimeoutError::Timeout) => {}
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
