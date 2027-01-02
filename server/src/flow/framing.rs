//! Writes the plan the user approves before anything is built.

use std::sync::Arc;
use std::time::Duration;

use fennec_core::command::Words;
use fennec_core::conversation::{Conversation, Phase, Role};
use fennec_core::plan::{CheckBefore, Frame};
use fennec_core::view::failure::NO_PLAN;
use fennec_core::{prompts, reply};

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::flow::turn::{self, Did, On};
use crate::flow::{chat, spawn};
use crate::store::now;
use crate::workspace::commands;

/// Times a plan is asked for, when it cannot be read.
const ATTEMPTS: usize = 2;
/// The user waits for the plan, and a check of something not built yet often waits for it.
const CHECK_TIME: Duration = Duration::from_secs(20);

/// What to write the plan from, besides the conversation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Brief {
    /// Added to what is asked: a correction, answers.
    pub extra: String,
    /// The questions were answered: no other may come.
    pub last: bool,
    /// A plan already written.
    pub given: Option<Frame>,
    /// The workflow it is for, "" for none. A correction does not say it.
    pub flow: Option<String>,
    /// What the user just said, not in the log yet.
    pub words: Option<Words>,
}

/// Starts to write the plan in the background.
pub fn begin(app: &Arc<Fennec>, id: &str, brief: Brief) -> Result<()> {
    let stop = app.store.stop(id)?;
    app.store.change(id, |c| {
        c.begin_plan(brief.flow.as_deref(), brief.words.clone(), now())?;
        stop.clear();
        Ok(())
    })?;
    spawn(app, id, move |app, id| run(app, id, brief));
    Ok(())
}

/// Starts the plan when the user leaves, with the last thing they said, "" for nothing, and the workflow they chose, ""
/// for none.
pub fn hand_over(app: &Arc<Fennec>, id: &str, last: &str, flow: &str) -> Result<()> {
    if !flow.is_empty() && app.factory.read().flow(flow)?.graph.steps().is_empty() {
        return Err(ApiError::busy("This workflow has no step yet"));
    }
    let flow = Some(flow.to_owned());
    if last.is_empty() {
        return begin(
            app,
            id,
            Brief {
                flow,
                ..Brief::default()
            },
        );
    }
    let source = app.store.get(id)?.source;
    let words = commands::words(&app.config.home, source.as_deref(), last)?;
    let brief = Brief {
        extra: format!("The user just said: {}", words.received()),
        flow,
        words: Some(words),
        ..Brief::default()
    };
    begin(app, id, brief)
}

/// Writes the plan again after a failure, for the same workflow, with the last thing the user said.
pub fn again(app: &Arc<Fennec>, id: &str) -> Result<()> {
    let c = app.store.get(id)?;
    let mut latest = c.messages.iter().rev();
    let last = latest
        .find(|message| message.role == Role::User)
        .ok_or_else(|| ApiError::busy("say what you want first"))?;
    let brief = Brief {
        extra: format!("The user just said: {}", last.received()),
        flow: Some(c.flow.clone()),
        ..Brief::default()
    };
    begin(app, id, brief)
}

/// Writes the plan again, with the user's answers.
pub fn answers(app: &Arc<Fennec>, id: &str, answers: &[String]) -> Result<()> {
    let c = app.store.get(id)?;
    let frame = c.frame.filter(|_| c.phase == Phase::Questions);
    let frame = frame.ok_or_else(|| ApiError::busy("no questions to answer"))?;
    let lines: Vec<String> = frame
        .questions
        .iter()
        .zip(answers)
        .map(|(question, answer)| format!("Q: {}\nA: {answer}", question.q))
        .collect();
    let extra = format!("Questions and answers:\n{}", lines.join("\n"));
    begin(
        app,
        id,
        Brief {
            extra,
            last: true,
            ..Brief::default()
        },
    )
}

/// Writes the plan, or says why there is none. Stopped for a message that could not wait, it starts again with it.
fn run(app: &Arc<Fennec>, id: &str, brief: Brief) -> Result<()> {
    let copies = app.store.copies(id);
    let c = app.store.get(id)?;
    copies.refresh(c.source.as_deref())?;
    let (asks, repeats) = asked_by_flow(app, &c)?;
    let again = |said: String| Brief {
        extra: format!(
            "{}\nThe user just said, while you wrote the plan: {said}",
            brief.extra
        ),
        last: brief.last,
        ..Brief::default()
    };
    let (mut written, did) = match brief.given.clone() {
        Some(frame) => (Ok(frame), Did::default()),
        None => write(
            app,
            id,
            &(c.debrief() + &c.told_runs() + &asks + &brief.extra),
        )?,
    };
    if let Some(said) = hurried(app, id, &did)? {
        return run(app, id, again(said));
    }
    if let Ok(frame) = &mut written
        && !repeats
    {
        // The steps of the workflow are its tasks: the user must not approve others.
        frame.tasks.clear();
    }
    let stop = app.store.stop(id)?;
    let mut frame = match written {
        Ok(frame) => frame,
        Err(reason) => {
            app.lives.end(id);
            return app.store.update(id, |c| {
                c.rest();
                c.phase = Phase::Chat;
                if stop.is_set() {
                    c.say(Role::System, "Stopped.", now());
                } else {
                    c.fail(&reason, now());
                }
                c.attach(did.steps, did.took);
            });
        }
    };
    if brief.last {
        frame.questions.clear();
    }
    if !frame.check.is_empty() {
        frame.check_before = match app
            .engine
            .check(&frame.check, &copies.base(), &stop, CHECK_TIME)
        {
            Ok(checked) if checked.passed => CheckBefore::Passes,
            Ok(_) => CheckBefore::Fails,
            Err(_) => CheckBefore::Unknown,
        };
    }
    if let Some(said) = hurried(app, id, &did)? {
        return run(app, id, again(said));
    }
    let pending = copies.pending();
    app.lives.end(id);
    let late = app.store.update(id, |c| {
        if !did.steps.is_empty() {
            c.say(Role::Agent, "", now());
            c.attach(did.steps, did.took);
        }
        c.set_pending(pending);
        c.propose(frame, now());
        // What was said while it was written corrects it.
        if stop.is_set() {
            None
        } else {
            c.hear_late(now())
        }
    })?;
    if let Some(late) = late {
        chat::go_on(app, id, late);
    }
    Ok(())
}

/// What the user could not wait to say, when the plan was stopped for it. What was done until then stays above it.
fn hurried(app: &Fennec, id: &str, did: &Did) -> Result<Option<String>> {
    let stop = app.store.stop(id)?;
    if !stop.is_set() {
        return Ok(None);
    }
    let said = app.store.update(id, |c| {
        if !c.hurried() {
            return None;
        }
        stop.clear();
        if !did.steps.is_empty() {
            c.say(Role::Agent, "", now());
            c.attach(did.steps.clone(), did.took);
        }
        c.read_hurried(now())
    })?;
    if said.is_some() {
        app.lives.end(id);
    }
    Ok(said)
}

/// What the workflow of a conversation wants in its plan, and whether it does something for each task. Nothing, and yes,
/// without a workflow.
fn asked_by_flow(app: &Fennec, c: &Conversation) -> Result<(String, bool)> {
    if c.flow.is_empty() {
        return Ok((String::new(), true));
    }
    let team = app.factory.read();
    let flow = team.flow(&c.flow)?;
    Ok((flow.asks(&team.agents), flow.graph.repeats()))
}

/// The plan or why there is none, and what was done to write it.
type Written = (std::result::Result<Frame, String>, Did);

/// Asks for the plan, again when it cannot be read.
fn write(app: &Fennec, id: &str, extra: &str) -> Result<Written> {
    let today = jiff::Zoned::now().strftime("%A %d %B %Y").to_string();
    let (mut extra, mut reason) = (extra.to_owned(), String::new());
    let mut did = Did::default();
    let on = On::by(app.store.get(id)?.host.as_ref());
    for _ in 0..ATTEMPTS {
        let prompt = prompts::fill(prompts::FRAME, &[("today", &today), ("extra", &extra)]);
        let turn = turn::ask(app, id, &prompt, on, true)?;
        did.add(turn.did);
        let said = match turn.text {
            Ok(said) => said,
            Err(error) => return Ok((Err(format!("Engine error: {error}")), did)),
        };
        match reply::object(&said) {
            Ok(raw) => return Ok((Ok(Frame::read(&raw)), did)),
            Err(error) => {
                reason = error.to_string();
                extra = format!("Your last reply was not valid JSON: {reason}\n{extra}");
            }
        }
    }
    Ok((Err(format!("{NO_PLAN}{reason}")), did))
}
