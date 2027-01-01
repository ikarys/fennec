//! What the user says, and the answer.

use std::sync::Arc;

use fennec_core::command::Words;
use fennec_core::conversation::{Conversation, Heard, Role};
use fennec_core::factory::agent::Rights;
use fennec_core::plan::{self, Frame, Question};
use fennec_core::prepared::Prepared;
use fennec_core::waiting::Late;
use fennec_core::{prompts, reply};

use crate::error::Result;
use crate::fennec::Fennec;
use crate::flow::framing::{self, Brief};
use crate::flow::prepare::prepare;
use crate::flow::turn::{self, On};
use crate::flow::{rewind, spawn};
use crate::memory;
use crate::review::filing;
use crate::store::now;
use crate::workspace::commands;

/// Takes a message: a note for the work, or something to answer.
pub fn hear(app: &Arc<Fennec>, id: &str, text: &str) -> Result<()> {
    hear_after(app, id, text, |_| Ok(()))
}

/// Takes a message, a command replaced by its prompt, once the conversation is made ready for it. A refusal of either changes nothing.
pub fn hear_after(
    app: &Arc<Fennec>,
    id: &str,
    text: &str,
    ready: impl FnOnce(&mut Conversation) -> Result<()>,
) -> Result<()> {
    let source = app.store.get(id)?.source;
    if let Some(fact) = commands::to_remember(&app.config.home, source.as_deref(), text) {
        return memory::remember(app, id, fact);
    }
    let words = commands::words(&app.config.home, source.as_deref(), text)?;
    take(app, id, words, ready)
}

/// Takes words whose prompt is ready.
pub fn take(
    app: &Arc<Fennec>,
    id: &str,
    words: Words,
    ready: impl FnOnce(&mut Conversation) -> Result<()>,
) -> Result<()> {
    let stop = app.store.stop(id)?;
    let received = words.received();
    let heard = app.store.change(id, |c| {
        ready(c)?;
        let heard = c.hear(words, now())?;
        if matches!(heard, Heard::Answer { .. }) {
            stop.clear();
        }
        Ok(heard)
    })?;
    if let Heard::Answer { planned } = heard {
        spawn(app, id, move |app, id| answer(app, id, &received, planned));
    }
    Ok(())
}

/// Answers what came too late to be read by the turn before.
pub fn go_on(app: &Arc<Fennec>, id: &str, Late { text, planned }: Late) {
    spawn(app, id, move |app, id| answer(app, id, &text, planned));
}

/// Starts a session that another one prepared.
pub fn open(app: &Arc<Fennec>, id: &str) -> Result<()> {
    let stop = app.store.stop(id)?;
    let text = app.store.change(id, |c| {
        let text = c.open(now())?;
        stop.clear();
        Ok(text)
    })?;
    spawn(app, id, move |app, id| answer(app, id, &text, false));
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
    let c = app.store.get(id)?;
    copies.refresh(c.source.as_deref())?;
    let before = rewind::mark(app, &c, &c.pending);
    let team = app.factory.read();
    let (host, aside) = app.store.update(id, |c| {
        // Kept for the whole turn: the user may pick someone else meanwhile, for the next one.
        let host = c.introduce(&team);
        let request = c.messages.last_mut();
        let aside = request.map(|request| {
            request.mark = before;
            request.aside.clone()
        });
        (host, aside.unwrap_or_default())
    })?;
    // Its agent was away while a team worked.
    let told = format!("{aside}{}{text}", c.debrief());
    // While a plan waits, the turn runs on a copy: nothing can be built before the approval.
    let turn = if planned {
        turn::ask(
            app,
            id,
            &format!("{told}\n\n{}", prompts::PLAN_NOTE),
            On::Copy(host.as_ref().map_or(Rights::ALL, |host| host.may)),
            false,
        )?
    } else {
        turn::ask(app, id, &told, On::by(host.as_ref()), false)?
    };
    let (pending, stop) = (copies.pending(), app.store.stop(id)?);
    let after = rewind::mark(app, &app.store.get(id)?, &pending);
    let (mut brief, mut session, mut late, mut answered) = (None, None, None, false);
    app.lives.end(id);
    app.store.update(id, |c| {
        c.rest();
        c.set_pending(pending);
        match turn.text {
            _ if stop.is_set() => {
                c.say(Role::System, "Stopped.", now());
                c.attach(turn.did.steps, turn.did.took);
            }
            Err(error) => {
                c.fail(&format!("Engine error: {error}"), now());
                c.attach(turn.did.steps, turn.did.took);
            }
            Ok(said) => {
                c.debriefed();
                let (said, mut keeps) = reply::to_keep(&said);
                let known = app.memory.read();
                // The factory works without the user, and what is kept is not proposed again.
                keeps.retain(|offer| !c.is_work() && !known.knows(&offer.text));
                let read = read(&said, c);
                // What it did to come to a plan is worth seeing, even without a word.
                if !read.said.is_empty() || !turn.did.steps.is_empty() || !keeps.is_empty() {
                    c.say(Role::Agent, read.said, now());
                    c.attach(turn.did.steps, turn.did.took);
                    c.sign(host.as_ref());
                    if let Some(answer) = c.messages.last_mut() {
                        answer.mark = after;
                        answer.keeps = keeps;
                    }
                    c.tell_dropped(host.as_ref(), now());
                }
                c.asked = read.asked;
                c.next = read.next;
                // A work of the factory has its own steps: more to do goes to its team, not to a plan.
                brief = read.plan.filter(|_| !c.take_more(text, now()));
                session = read.session;
                // A plan is written first: they may correct it.
                late = brief.is_none().then(|| c.hear_late(now())).flatten();
                answered = brief.is_none() && late.is_none();
            }
        }
    })?;
    if let Some(session) = session {
        prepare(app, id, session)?;
    }
    if let Some(late) = late {
        go_on(app, id, late);
    }
    if answered {
        filing::by_itself(app, id)?;
    }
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
    /// The session it prepared.
    session: Option<Prepared>,
    /// What it expects the user to say next.
    next: String,
}

/// Tells an answer in `c` from questions, a request for a plan, a plan given at once, and another session.
fn read(said: &str, c: &Conversation) -> Reading {
    let wants_plan = said.contains(reply::HANDOFF);
    let (said, next) = reply::next_step(said.replace(reply::HANDOFF, "").trim());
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
    let session = Prepared::read(&written, c);
    if session.is_some() {
        return Reading {
            said: reply::around(&said),
            plan,
            session,
            ..Reading::default()
        };
    }
    // A plan asks its own questions.
    if wants_plan || frame.questions.is_empty() {
        return Reading {
            said,
            plan,
            next,
            ..Reading::default()
        };
    }
    Reading {
        said: without_pictures(&reply::around(&said), &frame.questions),
        asked: frame.questions,
        plan,
        session,
        // The answers to its questions come first.
        next: String::new(),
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
        assert_eq!(read("hi", &Conversation::default()).said, "hi");
        let request = Reading {
            plan: Some(Brief::default()),
            ..Reading::default()
        };
        assert_eq!(read(" [[HANDOFF]] ", &Conversation::default()), request);
        assert_eq!(
            read(r#"Look: {"a": 1}"#, &Conversation::default()).said,
            r#"Look: {"a": 1}"#
        );
        let next = read("Done.\n[[NEXT: add the tests]]", &Conversation::default());
        assert_eq!(
            (next.said.as_str(), next.next.as_str()),
            ("Done.", "add the tests")
        );
        let asking = read(
            "See.\n```json\n{\"questions\": [{\"q\": \"Which?\"}, {}]}\n```",
            &Conversation::default(),
        );
        assert_eq!((asking.said.as_str(), asking.asked.len()), ("See.", 1));
        let twice = read(
            "See.\n\n![Both](.fennec/a.png)\n{\"questions\": [{\"q\": \"Which?\", \"picture\": \".fennec/a.png\"}]}",
            &Conversation::default(),
        );
        assert_eq!(twice.said, "See.");
        let given = read(r#"{"goal": "g", "proof": "p"}"#, &Conversation::default());
        assert_eq!(given.said, "");
        assert_eq!(given.plan.unwrap().given.unwrap().goal, "g");
    }
}
