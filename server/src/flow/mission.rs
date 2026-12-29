//! Does an approved work alone: each task until it is proved, then the whole, then the page the user comes back to.

use std::sync::Arc;

use fennec_core::conversation::{Ending, Role};
use fennec_core::plan::{Frame, TaskStatus};
use fennec_core::prepared::Prepared;
use fennec_core::report::{ItemResult, ItemStatus, Notes};
use fennec_core::{prompts, reply};
use serde_json::{Map, Value, json};

use crate::error::Result;
use crate::fennec::Fennec;
use crate::flow::judge::{self, Piece};
use crate::flow::prepare::prepare;
use crate::flow::turn::{self, On};
use crate::review::{accept, proposal};
use crate::store::now;

/// Attempts at one piece of work before it is called off track.
const ATTEMPTS: usize = 3;

/// Runs a work that is in line, to its end or until it is stopped.
pub fn run(app: &Arc<Fennec>, id: &str) {
    let mut summaries = Vec::new();
    let ended = start(app, id).and_then(|started| {
        if started {
            work(app, id, &mut summaries)
        } else {
            Ok(())
        }
    });
    if let Err(error) = ended {
        let ending = Ending::OffTrack {
            error: error.message,
        };
        // An error here means that the state cannot be written: the work stays as it is until the next start.
        let _ = app
            .store
            .update(id, |c| c.end_work(ending, &summaries, now()));
    }
}

/// Takes the work out of the line. False when it left it meanwhile.
fn start(app: &Fennec, id: &str) -> Result<bool> {
    let stop = app.store.stop(id)?;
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
        let c = app.store.get(id)?;
        let frame = c.frame.clone().unwrap_or_default();
        let piece = match frame.next_task() {
            _ if stop.is_set() => return end(app, id, Ending::Stopped, summaries),
            Some(task) => Piece {
                task: Some(task.id.clone()),
                title: task.title.clone(),
                proof: task.proof.clone(),
                check: task.check.clone(),
            },
            None if frame.tasks.is_empty() => Piece::whole(&c),
            None => break,
        };
        let result = attempt(app, id, &piece)?;
        if result.status == ItemStatus::Stopped {
            return end(app, id, Ending::Stopped, summaries);
        }
        summaries.extend(Some(result.summary.clone()).filter(|summary| !summary.is_empty()));
        let pending = app.store.copies(id).pending();
        app.store.update(id, |c| {
            c.set_pending(pending);
            match (&piece.task, &mut c.frame) {
                (Some(task), Some(frame)) => settle(frame, task, result),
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
    while attempts < ATTEMPTS {
        if stop.is_set() {
            return Ok(ItemResult::stopped());
        }
        let (prompt, notes) = hand_over(app, id, piece, &retry)?;
        let said = match turn::ask(app, id, &prompt, On::Work)?.text {
            Ok(said) => said,
            // The model left: it is waited for, and this was not an attempt.
            Err(_) if !app.engine.reachable() => continue,
            Err(error) => {
                attempts += 1;
                retry = format!("Previous attempt failed: {error}\n");
                continue;
            }
        };
        // Dropped only once read: a restart or a model that left must not lose what the user said.
        app.store
            .update(id, |c| drop(c.notes.drain(..notes.min(c.notes.len()))))?;
        let raw = match reply::object(&said) {
            Ok(raw) => raw,
            Err(error) => {
                attempts += 1;
                retry = format!("Previous reply was not valid JSON: {error}\n");
                continue;
            }
        };
        change_list(app, id, &raw)?;
        // Only the user asks for a session: here, in a note.
        if notes > 0
            && let Some(session) = Prepared::read(&raw, &app.store.get(id)?)
        {
            prepare(app, id, session)?;
        }
        if reply::text(&raw, "status") == "blocked" {
            note(app, id, &raw)?;
            return Ok(ItemResult::blocked(&raw));
        }
        let summary = reply::text(&raw, "summary");
        let (passed, evidence) = judge::verify(app, id, piece, &summary)?;
        if passed {
            note(app, id, &raw)?;
            return Ok(ItemResult::done(summary, evidence));
        }
        attempts += 1;
        retry = format!("Proof failed: {evidence}\n");
    }
    Ok(ItemResult::failed(&retry))
}

/// What the agent is told for one attempt, and how many of the user's notes it holds.
fn hand_over(app: &Fennec, id: &str, piece: &Piece, retry: &str) -> Result<(String, usize)> {
    let c = app.store.update(id, |c| {
        let task = piece
            .task
            .as_ref()
            .and_then(|task| c.frame.as_mut()?.task_mut(task));
        task.into_iter()
            .for_each(|task| task.status = TaskStatus::Doing);
        c.clone()
    })?;
    let frame = c.frame.unwrap_or_default();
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
    let notes = if c.notes.is_empty() {
        String::new()
    } else {
        format!("Notes from the user:\n{}\n", c.notes.join("\n"))
    };
    let tasks: Vec<Value> = frame
        .tasks
        .iter()
        .map(|task| json!([task.id, task.title, task.status]))
        .collect();
    let values = [
        ("goal", frame.goal.as_str()),
        ("limits", &limits),
        ("title", &piece.title),
        ("proof", &piece.proof),
        ("check_line", &check),
        ("notes", &notes),
        ("retry", retry),
        ("tasks", &Value::Array(tasks).to_string()),
    ];
    Ok((prompts::fill(prompts::TASK, &values), c.notes.len()))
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

/// Ends the work. A stop that came meanwhile wins.
fn end(app: &Arc<Fennec>, id: &str, ending: Ending, summaries: &[String]) -> Result<()> {
    let (pending, stop) = (app.store.copies(id).pending(), app.store.stop(id)?);
    app.store.update(id, |c| {
        let stopped = stop.is_set() && matches!(ending, Ending::Judged { .. });
        c.set_pending(pending);
        c.end_work(
            if stopped { Ending::Stopped } else { ending },
            summaries,
            now(),
        );
    })?;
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
    Ok(())
}
