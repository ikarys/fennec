//! One turn of the engine for a conversation: waits for the model, tells what it does, counts what it spends.

use std::path::Path;
use std::time::Duration;

use fennec_core::conversation::{Conversation, Phase};
use fennec_core::factory::agent::Rights;

use crate::engine::Ask;
use crate::error::Result;
use crate::fennec::Fennec;
use crate::store::now;

/// Longest turn.
const LONGEST: Duration = Duration::from_secs(1800);
/// Time between two looks at a model that does not answer.
const RETRY: Duration = Duration::from_secs(10);

/// Where a turn happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum On {
    /// In the conversation, on the agent's copy.
    Work,
    /// In the conversation, on a copy dropped afterwards: nothing can be built.
    Copy,
    /// Outside the conversation, on a copy dropped afterwards: a reader who did not do the work.
    Apart,
}

/// What a turn gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    /// The answer, or why there is none.
    pub text: std::result::Result<String, String>,
    /// The tools it used.
    pub steps: Vec<String>,
}

/// Asks the engine, once the model answers.
pub fn ask(app: &Fennec, id: &str, prompt: &str, on: On) -> Result<Turn> {
    if !wait_for_model(app, id)? {
        return Ok(Turn {
            text: Err("stopped".into()),
            steps: Vec::new(),
        });
    }
    let (copies, stop) = (app.store.copies(id), app.store.stop(id)?);
    let (work, memory) = (copies.work(), copies.engine());
    let c = app.store.get(id)?;
    // An agent of the factory has the rights the user gave it. A reader asked apart is nobody of the team.
    let job = c.job.as_ref().filter(|_| on != On::Apart);
    // Nobody seated has no right at all.
    let may = job.map(|job| job.seated().map_or(Rights::default(), |agent| agent.may));
    let session = c.session.as_deref().filter(|_| on != On::Apart);
    let ask = Ask {
        prompt,
        work: &work,
        memory: &memory,
        session,
        throwaway: on != On::Work || may.is_some_and(|may| !may.write),
        shell: may.is_none_or(|may| may.run),
        timeout: time_left(&c).unwrap_or(LONGEST).min(LONGEST),
    };
    let mut steps = Vec::new();
    let mut on_step = |step: String| {
        // Missing one line about what it does is no reason to stop it.
        let _ = app.store.update(id, |c| {
            c.activity.clone_from(&step);
            count(app, &memory, c);
        });
        steps.push(step);
    };
    let reply = {
        let _use = app.idle.hold();
        app.engine.ask(&ask, &mut on_step, &stop)
    };
    app.store.update(id, |c| {
        if on != On::Apart && reply.session.is_some() {
            c.session = reply.session;
        }
        count(app, &memory, c);
    })?;
    Ok(Turn {
        text: reply.text,
        steps,
    })
}

/// What is left of the time an agent was given for its step. `None` for a session, or once its work is over.
pub fn time_left(c: &Conversation) -> Option<Duration> {
    let job = c.job.as_ref().filter(|_| c.phase == Phase::Working)?;
    let given = f64::from(job.seated()?.limit) * 60.0;
    Some(Duration::try_from_secs_f64(given - (now() - job.since)).unwrap_or_default())
}

/// Counts the tokens. The context shown is the conversation's own, not the one of a question asked apart.
fn count(app: &Fennec, memory: &Path, c: &mut Conversation) {
    if let Some(usage) = app.engine.usage(memory, c.session.as_deref()) {
        c.usage = Some(usage);
    }
}

/// Waits until the model answers. False when stopped meanwhile.
fn wait_for_model(app: &Fennec, id: &str) -> Result<bool> {
    if app.engine.reachable() {
        return Ok(true);
    }
    let (stop, since) = (app.store.stop(id)?, now());
    app.store.update(id, |c| {
        c.activity = "Model unreachable, resuming as soon as it is back".into()
    })?;
    while !app.engine.reachable() {
        if stop.wait(RETRY) {
            return Ok(false);
        }
    }
    app.store.update(id, |c| {
        c.activity = "Working on it".into();
        // It did nothing meanwhile: this is not taken from its time.
        c.job.iter_mut().for_each(|job| job.since += now() - since);
    })?;
    Ok(true)
}
