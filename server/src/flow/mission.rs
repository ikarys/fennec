//! Does an approved work alone: each task until it is proved, then the whole, then the page the user comes back to.

use std::sync::Arc;

use fennec_core::conversation::{Conversation, Ending, Role};
use fennec_core::factory::graph::ME;
use fennec_core::plan::{Frame, Task, TaskStatus};
use fennec_core::prepared::Prepared;
use fennec_core::report::{ItemResult, ItemStatus, Notes};
use fennec_core::{prompts, reply};
use serde_json::{Map, Value, json};

use crate::error::Result;
use crate::factory::after;
use crate::fennec::Fennec;
use crate::flow::judge::{self, Piece};
use crate::flow::prepare::prepare;
use crate::flow::turn::{self, On};
use crate::review::{accept, filing, proposal};
use crate::store::now;

/// Attempts at one piece of work before it is called off track.
const ATTEMPTS: usize = 3;

/// What an attempt is told when the one before was stopped for the notes of the user.
const CUT_FOR_NOTES: &str = "You were stopped in the middle of this task so that you read the notes of the user at once. \
                             What you did so far is still in the folder: go on from there.\n";

/// Runs a work that is in line, to its end or until it is stopped.
pub fn run(app: &Arc<Fennec>, id: &str) {
    let mut summaries = Vec::new();
    let ended = match start(app, id) {
        Ok(false) => return,
        Ok(true) => work(app, id, &mut summaries),
        Err(error) => Err(error),
    };
    if let Err(error) = ended {
        let ending = Ending::OffTrack {
            error: error.message,
        };
        // An error here means that the state cannot be written: the work stays as it is until the next start.
        let _ = app
            .store
            .update(id, |c| c.end_work(ending, &summaries, now()));
    }
    // The work is ended whatever happens here: the agent only learns it later.
    let _ = after::ended(app, id);
}

/// Takes the work out of the line. False when it left it meanwhile.
fn start(app: &Fennec, id: &str) -> Result<bool> {
    let (stop, c) = (app.store.stop(id)?, app.store.get(id)?);
    if c.is_work() {
        // It may have waited long enough for the folder to change.
        app.store.copies(id).refresh(c.source.as_deref())?;
    }
    app.store.update(id, |c| {
        let started = c.begin_work(now());
        if started {
            stop.clear();
        }
        started
    })
}

/// Does each task in turn, or the whole at once, then ends the work.
fn work(app: &Arc<Fennec>, id: &str, summaries: &mut Vec<String>) -> Result<()> {
    let stop = app.store.stop(id)?;
    loop {
        heeds(app, id)?;
        let c = app.store.get(id)?;
        let frame = c.frame.clone().unwrap_or_default();
        let piece = match frame.next_task() {
            _ if stop.is_set() => return end(app, id, Ending::Stopped, summaries),
            // One question at a time: what comes next may depend on the answer.
            Some(task) if c.held(task) => break,
            Some(task) if task.who == ME => {
                app.store.update(id, |c| c.call(&task.id))?;
                break;
            }
            Some(_) if gives_way(app, &c) => return app.store.update(id, |c| c.yield_place()),
            Some(task) => Piece::of(task),
            None if frame.tasks.is_empty() => Piece::whole(&c),
            None => break,
        };
        let result = attempt(app, id, &piece)?;
        if result.status == ItemStatus::Stopped {
            return end(app, id, Ending::Stopped, summaries);
        }
        let refused = result.status == ItemStatus::Refused;
        summaries
            .extend(Some(result.summary.clone()).filter(|summary| !summary.is_empty() && !refused));
        let pending = app.store.copies(id).pending();
        app.store.update(id, |c| {
            c.set_pending(pending);
            match (&piece.task, &mut c.frame) {
                (Some(task), Some(frame)) => {
                    settle(frame, task, result.clone());
                    c.hand_on(task, &result, now());
                }
                _ => c.last_item = Some(result),
            }
        })?;
        if piece.task.is_none() {
            break;
        }
    }
    let ending = conclude(app, id, summaries)?;
    end(app, id, ending, summaries)
}

/// Whether the user stopped what ran to have their notes read at once. This stop is over then: the work goes on.
fn heeds(app: &Fennec, id: &str) -> Result<bool> {
    let stop = app.store.stop(id)?;
    if !stop.is_set() {
        return Ok(false);
    }
    app.store.update(id, |c| {
        let heeds = c.heed_notes();
        if heeds {
            stop.clear();
        }
        heeds
    })
}

/// A work of the factory leaves its place between two steps: to a session of the user, or while who comes next rests.
fn gives_way(app: &Fennec, c: &Conversation) -> bool {
    let first = || app.store.next_in_line(|c| !c.is_work()).is_some();
    c.is_work() && (first() || !app.factory.read().holds(c).is_empty())
}

/// Writes the result of a task in the plan.
fn settle(frame: &mut Frame, task: &str, result: ItemResult) {
    if let Some(task) = frame.task_mut(task) {
        task.status = result.status.of_task();
        task.summary = result.summary;
        task.question = result.question;
        task.evidence = result.evidence;
        task.options = result.options;
    }
}

/// Does one piece until it is proved, blocked, or out of attempts.
fn attempt(app: &Fennec, id: &str, piece: &Piece) -> Result<ItemResult> {
    let stop = app.store.stop(id)?;
    let (mut attempts, mut retry) = (0, String::new());
    let mut piece = piece.clone();
    app.store.update(id, |c| c.seat(&whose(c, &piece), now()))?;
    while attempts < ATTEMPTS {
        heeds(app, id)?;
        if stop.is_set() {
            return Ok(ItemResult::stopped());
        }
        if turn::time_left(&app.store.get(id)?).is_some_and(|left| left.is_zero()) {
            return Ok(ItemResult::failed(&format!("It ran out of time. {retry}")));
        }
        let prompt = hand_over(app, id, &piece, &retry)?;
        let turn = turn::ask(app, id, &prompt, On::Work, false)?;
        let task = piece.task.as_deref().unwrap_or_default();
        app.lives.end(id);
        app.store
            .update(id, |c| c.keep_steps(task, turn.did.steps))?;
        if heeds(app, id)? {
            // The user cut it: this was not an attempt.
            retry = CUT_FOR_NOTES.into();
            continue;
        }
        let said = match turn.text {
            Ok(said) => said,
            // It is waited for, and this was not an attempt.
            Err(_) if turn.model_left => continue,
            Err(error) => {
                attempts += 1;
                retry = format!("Previous attempt failed: {error}\n");
                continue;
            }
        };
        let noted = app.store.update(id, Conversation::drop_told)?;
        let raw = match reply::object(&said) {
            Ok(raw) => raw,
            Err(error) => {
                attempts += 1;
                retry = format!("Previous reply was not valid JSON: {error}\n");
                continue;
            }
        };
        if app.store.get(id)?.job.is_none() {
            change_list(app, id, &raw)?;
        }
        // Only the user asks for a session: here, in a note.
        if noted && let Some(session) = Prepared::read(&raw, &app.store.get(id)?) {
            prepare(app, id, session)?;
        }
        // Only the user can say that a proof is wrong: here too, in a note.
        if noted
            && let Some(asked) = raw.get("correction").and_then(Value::as_object)
            && app.store.update(id, |c| c.correct(asked, now()))?
        {
            piece = piece.again(&app.store.get(id)?);
        }
        if reply::text(&raw, "status") == "blocked" {
            note(app, id, &raw)?;
            return Ok(ItemResult::blocked(&raw));
        }
        if reply::text(&raw, "status") == "refused"
            && let Some(refused) = refusal(&app.store.get(id)?, &piece, &raw)
        {
            note(app, id, &raw)?;
            return Ok(refused);
        }
        let summary = reply::text(&raw, "summary");
        let (passed, evidence) = judge::verify(app, id, &piece, &summary)?;
        if heeds(app, id)? {
            retry = CUT_FOR_NOTES.into();
            continue;
        }
        if passed {
            note(app, id, &raw)?;
            return Ok(ItemResult::done(&raw, evidence));
        }
        attempts += 1;
        retry = format!("Proof failed: {evidence}\n");
    }
    Ok(ItemResult::failed(&retry))
}

/// Who does a piece of a work of the factory: the agent of its step, else who answers for the work.
fn whose(c: &Conversation, piece: &Piece) -> String {
    let Some(job) = &c.job else {
        return String::new();
    };
    let frame = c.frame.as_ref();
    let task = piece.task.as_ref().and_then(|task| frame?.task(task));
    let who = task.map_or(&job.who, |task| &task.who);
    if who.is_empty() {
        job.answerer()
    } else {
        who.clone()
    }
}

/// What a refusal gives: the work goes back, or the user decides when it can go to nobody. `None` for a session.
fn refusal(c: &Conversation, piece: &Piece, raw: &Map<String, Value>) -> Option<ItemResult> {
    let graph = c.job.as_ref()?.graph.as_ref();
    let refused = ItemResult::refused(raw);
    let back = graph.and_then(|graph| graph.back_of(piece.task.as_deref()?));
    Some(if back.is_some() {
        refused
    } else {
        ItemResult {
            status: ItemStatus::Blocked,
            question: refused.summary.clone(),
            ..refused
        }
    })
}

/// What the agent is told for one attempt, the notes of the user with it.
fn hand_over(app: &Fennec, id: &str, piece: &Piece, retry: &str) -> Result<String> {
    let (c, notes) = app.store.update(id, |c| {
        let task = piece
            .task
            .as_ref()
            .and_then(|task| c.frame.as_mut()?.task_mut(task));
        task.into_iter()
            .for_each(|task| task.status = TaskStatus::Doing);
        let notes = c.tell_notes();
        (c.clone(), notes)
    })?;
    let step = piece.task.as_deref().unwrap_or_default();
    let member = c.job.as_ref().map_or_else(
        || c.back_to_itself().to_owned(),
        |job| job.brief(step, &whose(&c, piece)),
    );
    let tasks: Vec<Task> = c.around(step).into_iter().cloned().collect();
    let frame = c.frame.unwrap_or_default();
    let brief = if frame.brief.is_empty() {
        String::new()
    } else {
        format!("What everyone on this work must know: {}\n", frame.brief)
    };
    let limits = if frame.limits.is_empty() {
        "(none)".into()
    } else {
        frame.limits.join(", ")
    };
    let check = if piece.check.is_empty() {
        String::new()
    } else {
        format!("Prove it with: {}\n", piece.check)
    };
    let notes = if notes.is_empty() {
        notes
    } else {
        format!("Notes from the user:\n{notes}\n")
    };
    let tasks: Vec<Value> = tasks
        .iter()
        .map(|task| json!([task.id, task.title, task.status]))
        .collect();
    let values = [
        ("member", member.as_str()),
        ("goal", frame.goal.as_str()),
        ("brief", &brief),
        ("limits", &limits),
        ("title", &piece.title),
        ("proof", &piece.proof),
        ("check_line", &check),
        ("notes", &notes),
        ("retry", retry),
        ("tasks", &Value::Array(tasks).to_string()),
    ];
    Ok(prompts::fill(prompts::TASK, &values))
}

/// Applies the changes the agent asks for in the list of tasks, and keeps a trace of them for the user.
fn change_list(app: &Fennec, id: &str, raw: &Map<String, Value>) -> Result<()> {
    let Some(changes) = raw.get("list_changes").and_then(Value::as_object) else {
        return Ok(());
    };
    app.store.update(id, |c| {
        if let (Some(frame), Some(report)) = (&mut c.frame, &mut c.report) {
            report
                .list_changes
                .extend(frame.change_list(changes, &mut c.additions));
        }
    })
}

/// Keeps what the user must know on return.
fn note(app: &Fennec, id: &str, raw: &Map<String, Value>) -> Result<()> {
    let notes = Notes::read(raw);
    app.store.update(id, |c| {
        c.report.iter_mut().for_each(|report| report.note(&notes));
        c.next = reply::offered(&reply::text(raw, "next"));
    })
}

/// Tells how the work ends once nothing is left to do, after a look at the whole.
fn conclude(app: &Fennec, id: &str, summaries: &[String]) -> Result<Ending> {
    let c = app.store.get(id)?;
    let frame = c.frame.clone().unwrap_or_default();
    let last = c.last_item.clone().unwrap_or_default();
    let whole = frame.tasks.is_empty();
    if frame.count(TaskStatus::Blocked) > 0 || (whole && last.status == ItemStatus::Blocked) {
        return Ok(Ending::Blocked);
    }
    if if whole {
        last.status != ItemStatus::Done
    } else {
        !frame.all_settled()
    } {
        return Ok(Ending::OffTrack {
            error: String::new(),
        });
    }
    if !c.notes.is_empty() {
        // No need to judge what is about to change.
        return Ok(Ending::Judged {
            passed: false,
            evidence: String::new(),
            removed: None,
        });
    }
    // Read in the plan: the first ones may have been done before a restart, or before it gave its place.
    let done = frame.tasks.iter().map(|task| task.summary.clone());
    let done: Vec<String> = done.filter(|summary| !summary.is_empty()).collect();
    let summaries = if whole { summaries } else { &done };
    let (passed, evidence) = if whole {
        (true, last.evidence)
    } else {
        judge::verify(app, id, &Piece::whole(&c), &summaries.join("\n"))?
    };
    let mut removed = Some(Vec::new());
    if passed {
        if frame.count(TaskStatus::Done) > 1 {
            judge::close(app, id, summaries)?;
        }
        removed = judge::losses(app, id, &frame.goal)?;
        proposal::prepare(app, id, &summaries.join("\n"))?;
    }
    Ok(Ending::Judged {
        passed,
        evidence,
        removed,
    })
}

/// Ends the work. A stop that came meanwhile wins, unless it was for a note: that one sends the work back in line.
fn end(app: &Arc<Fennec>, id: &str, ending: Ending, summaries: &[String]) -> Result<()> {
    let (pending, stop) = (app.store.copies(id).pending(), app.store.stop(id)?);
    app.store.update(id, |c| {
        let stopped = stop.is_set() && !c.heed_notes() && matches!(ending, Ending::Judged { .. });
        c.set_pending(pending);
        c.end_work(
            if stopped { Ending::Stopped } else { ending },
            summaries,
            now(),
        );
    })?;
    file(app, id)
}

/// Puts what a work gave where the user wants it, when they chose that it goes without asking. What a team did waits until
/// they looked at it.
pub fn file(app: &Fennec, id: &str) -> Result<()> {
    if app.store.get(id)?.unread_result() {
        return Ok(());
    }
    // The work is ended and safe: a commit that is refused is only something to tell.
    if let Err(error) = accept::by_itself(app, id) {
        app.store.update(id, |c| {
            c.say(
                Role::System,
                format!("Not committed by itself: {}", error.message),
                now(),
            )
        })?;
    }
    filing::by_itself(app, id)
}
