//! What the user says, and the answer.

use std::sync::Arc;

use fennec_core::conversation::{Heard, Role};
use fennec_core::plan::{self, Frame, Question};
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

/// Takes the answers to the questions that wait: said in the discussion, or given to the plan.
pub fn settle(app: &Arc<Fennec>, id: &str, answers: &[String]) -> Result<()> {
    let c = app.store.get(id)?;
    if c.asked.is_empty() {
        framing::answers(app, id, answers)
    } else {
        hear(app, id, &plan::said_answers(&c.asked, answers))
    }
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
                let read = read(&said);
                if !read.said.is_empty() {
                    c.answer(read.said, turn.steps, now());
                }
                c.asked = read.asked;
                brief = read.plan;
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

/// What the agent's words hold.
#[derive(Debug, Default, PartialEq, Eq)]
struct Reading {
    /// What it says to the user.
    said: String,
    /// What it asks them to pick.
    asked: Vec<Question>,
    /// It wants a plan, or gave one.
    plan: Option<Brief>,
}

/// Tells an answer from questions, from a request for a plan, and from a plan given at once.
fn read(said: &str) -> Reading {
    let wants_plan = said.contains(reply::HANDOFF);
    let said = said.replace(reply::HANDOFF, "").trim().to_owned();
    let written = reply::object(&said).unwrap_or_default();
    // It sometimes answers a correction with the new plan itself.
    let frame = Frame::read(&written);
    if !frame.goal.is_empty() && !frame.proof.is_empty() {
        let given = Brief {
            given: Some(frame),
            ..Brief::default()
        };
        return Reading {
            plan: Some(given),
            ..Reading::default()
        };
    }
    let plan = wants_plan.then(Brief::default);
    // A plan asks its own questions.
    if wants_plan || frame.questions.is_empty() {
        return Reading {
            said,
            plan,
            ..Reading::default()
        };
    }
    Reading {
        said: without_pictures(&reply::around(&said), &frame.questions),
        asked: frame.questions,
        plan,
    }
}

/// What is said, without the pictures the card already shows.
fn without_pictures(said: &str, asked: &[Question]) -> String {
    let shown = |line: &&str| {
        let mut pictures = asked.iter().map(|question| question.picture.as_str());
        line.trim_start().starts_with("![")
            && pictures.any(|path| !path.is_empty() && line.contains(path))
    };
    let kept: Vec<&str> = said.lines().filter(|line| !shown(line)).collect();
    kept.join("\n").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_questions_a_request_and_a_plan_are_told_apart() {
        assert_eq!(read("hi").said, "hi");
        let request = Reading {
            plan: Some(Brief::default()),
            ..Reading::default()
        };
        assert_eq!(read(" [[HANDOFF]] "), request);
        assert_eq!(read(r#"Look: {"a": 1}"#).said, r#"Look: {"a": 1}"#);
        let asking = read("See.\n```json\n{\"questions\": [{\"q\": \"Which?\"}, {}]}\n```");
        assert_eq!((asking.said.as_str(), asking.asked.len()), ("See.", 1));
        let twice = read(
            "See.\n\n![Both](.fennec/a.png)\n{\"questions\": [{\"q\": \"Which?\", \"picture\": \".fennec/a.png\"}]}",
        );
        assert_eq!(twice.said, "See.");
        let given = read(r#"{"goal": "g", "proof": "p"}"#);
        assert_eq!(given.said, "");
        assert_eq!(given.plan.unwrap().given.unwrap().goal, "g");
    }
}
