//! What the user says, and the answer.

use std::sync::Arc;

use fennec_core::conversation::{Heard, Role};
use fennec_core::plan::Frame;
use fennec_core::{prompts, reply};

use crate::error::Result;
use crate::fennec::Fennec;
use crate::flow::framing::{self, Brief};
use crate::flow::spawn;
use crate::flow::turn::{self, On};
use crate::store::now;

/// Takes a message: a note for the work, or something to answer.
pub fn hear(app: &Arc<Fennec>, id: &str, text: &str) -> Result<()> {
    let stop = app.store.stop(id)?;
    let heard = app.store.change(id, |c| {
        let heard = c.hear(text, now())?;
        if matches!(heard, Heard::Answer { .. }) {
            stop.clear();
        }
        Ok(heard)
    })?;
    if let Heard::Answer { planned } = heard {
        let text = text.to_owned();
        spawn(app, id, move |app, id| answer(app, id, &text, planned));
    }
    Ok(())
}

/// Answers, then writes a plan when the work is big or when the message corrects the plan that waits.
fn answer(app: &Arc<Fennec>, id: &str, text: &str, planned: bool) -> Result<()> {
    let copies = app.store.copies(id);
    copies.refresh(app.store.get(id)?.source.as_deref())?;
    // While a plan waits, the turn runs on a copy: nothing can be built before the approval.
    let turn = if planned {
        turn::ask(
            app,
            id,
            &format!("{text}\n\n{}", prompts::PLAN_NOTE),
            On::Copy,
        )?
    } else {
        turn::ask(app, id, text, On::Work)?
    };
    let (pending, stopped) = (copies.pending(), app.store.stop(id)?.is_set());
    let mut brief = None;
    app.store.update(id, |c| {
        c.rest();
        c.set_pending(pending);
        match turn.text {
            _ if stopped => c.say(Role::System, "Stopped.", now()),
            Err(error) => c.say(Role::System, format!("Engine error: {error}"), now()),
            Ok(said) => {
                let (said, plan) = read(&said);
                if !said.is_empty() {
                    c.answer(said, turn.steps, now());
                }
                brief = plan;
            }
        }
    })?;
    let Some(brief) = brief else { return Ok(()) };
    let correction = if planned {
        format!("Correction from the user: {text}")
    } else {
        String::new()
    };
    framing::begin(
        app,
        id,
        Brief {
            extra: correction,
            ..brief
        },
    )
}

/// Tells an answer from a request for a plan, or from a plan given at once.
fn read(said: &str) -> (String, Option<Brief>) {
    let asked = said.contains(reply::HANDOFF);
    let said = said.replace(reply::HANDOFF, "").trim().to_owned();
    // It sometimes answers a correction with the new plan itself.
    let given = reply::object(&said).map(|raw| Frame::read(&raw)).ok();
    match given.filter(|frame| !frame.goal.is_empty() && !frame.proof.is_empty()) {
        Some(frame) => (
            String::new(),
            Some(Brief {
                given: Some(frame),
                ..Brief::default()
            }),
        ),
        None => (said, asked.then(Brief::default)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_a_request_and_a_plan_are_told_apart() {
        assert_eq!(read("hi"), ("hi".into(), None));
        assert_eq!(
            read(" [[HANDOFF]] "),
            (String::new(), Some(Brief::default()))
        );
        assert_eq!(read(r#"Look: {"a": 1}"#).1, None);
        let (said, brief) = read(r#"{"goal": "g", "proof": "p"}"#);
        assert_eq!(
            (said.as_str(), brief.unwrap().given.unwrap().goal.as_str()),
            ("", "g")
        );
    }
}
