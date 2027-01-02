//! Looks at a work with other eyes than its author's: is it proved, what was lost, which notes still hold.

use std::fmt::Write;
use std::time::Duration;

use fennec_core::changes::ChangeKind;
use fennec_core::conversation::{Conversation, Message, Role};
use fennec_core::plan::Task;
use fennec_core::report::Closing;
use fennec_core::text::{head, tail};
use fennec_core::{prompts, reply};
use serde_json::{Map, Value, json};

use crate::error::Result;
use crate::fennec::Fennec;
use crate::flow::turn::{self, On};
use crate::review::diff;

/// Longest proof command.
const CHECK_TIME: Duration = Duration::from_secs(600);
/// Characters of its output kept as evidence.
const EVIDENCE_KEPT: usize = 2000;
/// Characters of a diff a reader is given.
// ponytail: one cut for all files; read them one by one if big changes hide losses
const DIFF_KEPT: usize = 60_000;
/// Last messages of the user a reviewer reads.
const SAID_KEPT: usize = 8;

/// What has to be proved: the whole work, or one task of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// Its task, `None` for the whole work.
    pub task: Option<String>,
    /// What to do.
    pub title: String,
    /// What shows that it is done.
    pub proof: String,
    /// A command that proves it, "" when none can.
    pub check: String,
}

impl Piece {
    /// A task of the plan.
    pub fn of(task: &Task) -> Self {
        Self {
            task: Some(task.id.clone()),
            title: task.title.clone(),
            proof: task.proof.clone(),
            check: task.check.clone(),
        }
    }

    /// The same one, as the plan has it now.
    pub fn again(&self, c: &Conversation) -> Self {
        let task = c.frame.as_ref().zip(self.task.as_ref());
        let task = task.and_then(|(frame, id)| frame.task(id));
        task.map_or_else(|| Self::whole(c), Self::of)
    }

    /// The whole work.
    pub fn whole(c: &Conversation) -> Self {
        let frame = c.frame.clone().unwrap_or_default();
        Self {
            task: None,
            title: frame.goal,
            proof: frame.proof,
            check: frame.check,
        }
    }
}

/// Whether a piece of work holds, and what shows it: its command, else a reader who did not do it.
pub fn verify(app: &Fennec, id: &str, piece: &Piece, summary: &str) -> Result<(bool, String)> {
    let c = app.store.get(id)?;
    // Who changes nothing has nothing to prove: its word is the result.
    if let Some(reader) = reader(&c, piece) {
        return Ok((true, format!("Read by {reader}")));
    }
    if piece.check.is_empty()
        && let Some(reader) = c.read_by(piece.task.as_deref().unwrap_or_default())
    {
        // It reads the same thing, with the same eyes, and sends it back when it is wrong.
        return Ok((true, format!("Read by {reader}")));
    }
    prove(app, id, piece, summary)
}

/// The same, whoever did it and whoever was to read it: nothing is taken for granted.
pub fn prove(app: &Fennec, id: &str, piece: &Piece, summary: &str) -> Result<(bool, String)> {
    let (c, copies) = (app.store.get(id)?, app.store.copies(id));
    let Piece {
        title,
        proof,
        check,
        ..
    } = piece;
    if !check.is_empty() {
        let checked = app
            .engine
            .check(check, &copies.work(), &app.store.stop(id)?, CHECK_TIME)?;
        let output = tail(&checked.output, EVIDENCE_KEPT);
        return Ok((
            checked.passed,
            format!("$ {check}\n{output}").trim().to_owned(),
        ));
    }
    let changed: Vec<String> = copies
        .pending()
        .into_iter()
        .map(|change| format!("{} {}", change.kind.word(), change.path))
        .collect();
    let files = if changed.is_empty() {
        "(none)".into()
    } else {
        changed.join(", ")
    };
    let said = json!(last_said(&c, SAID_KEPT)).to_string();
    let values = [
        ("title", title.as_str()),
        ("proof", proof),
        ("summary", summary),
        ("files", &files),
        ("said", &said),
    ];
    Ok(
        match ask_apart(app, id, &prompts::fill(prompts::REVIEW, &values))? {
            Ok(raw) => (
                raw.get("ok") == Some(&Value::Bool(true)),
                reply::text(&raw, "why"),
            ),
            Err(error) => (false, error),
        },
    )
}

/// Who did a piece of a work of the factory, when they may not change files. "the team" when nobody there may.
fn reader(c: &Conversation, piece: &Piece) -> Option<String> {
    let job = c.job.as_ref()?;
    if !job.makes() {
        return Some("the team".into());
    }
    let agent = job.seated().filter(|agent| !agent.may.write);
    agent
        .filter(|_| piece.task.is_some())
        .map(|agent| agent.name.clone())
}

/// What the user had and lost, from a reader of the real changes. `None` when it could not tell.
pub fn losses(app: &Fennec, id: &str, goal: &str) -> Result<Option<Vec<String>>> {
    let copies = app.store.copies(id);
    let touched: Vec<_> = copies
        .pending()
        .into_iter()
        .filter(|change| change.kind != ChangeKind::Added)
        .collect();
    if touched.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let diff = cut_diff(
        &copies.base(),
        &copies.work(),
        touched.iter().map(|change| change.path.as_str()),
    );
    let prompt = prompts::fill(prompts::LOSS, &[("goal", goal), ("diff", &diff)]);
    let raw = ask_apart(app, id, &prompt)?.ok();
    Ok(raw
        .filter(|raw| raw.get("removed").is_some_and(Value::is_array))
        .map(|raw| reply::texts(&raw, "removed")))
}

/// Reads again the notes of a work done in several tasks: a later one may have settled what an earlier left open.
///
/// A reader who answers badly changes nothing: a note too many beats a warning lost.
pub fn close(app: &Fennec, id: &str, summaries: &[String]) -> Result<()> {
    let c = app.store.get(id)?;
    let (Some(frame), Some(report)) = (&c.frame, &c.report) else {
        return Ok(());
    };
    let check = if frame.check.is_empty() {
        "(none)"
    } else {
        &frame.check
    };
    let values = [
        ("goal", frame.goal.as_str()),
        ("proof", &frame.proof),
        ("check", check),
        ("done", &summaries.join("\n")),
        ("choices", &numbered(&report.choices)),
        ("unchecked", &numbered(&report.unchecked)),
    ];
    let read = ask_apart(app, id, &prompts::fill(prompts::CLOSE, &values))?.ok();
    let Some(closing) = read.as_ref().and_then(Closing::read) else {
        return Ok(());
    };
    app.store.update(id, |c| {
        c.report
            .iter_mut()
            .for_each(|report| report.close(&closing))
    })
}

/// Asks a reader who did not do the work, and reads the object it answers.
pub fn ask_apart(
    app: &Fennec,
    id: &str,
    prompt: &str,
) -> Result<std::result::Result<Map<String, Value>, String>> {
    let said = turn::ask(app, id, prompt, On::Apart, true)?.text;
    Ok(said.and_then(|said| reply::object(&said).map_err(|error| error.to_string())))
}

/// The diffs of some files, one after the other, up to what a reader can take.
pub fn cut_diff<'a>(
    base: &std::path::Path,
    work: &std::path::Path,
    paths: impl Iterator<Item = &'a str>,
) -> String {
    let diffs: Vec<String> = paths.map(|path| diff::unified(base, work, path)).collect();
    let whole = diffs.join("\n");
    let kept = head(&whole, DIFF_KEPT);
    if kept.len() < whole.len() {
        format!("{kept}\n(cut: read the rest in the files)")
    } else {
        whole
    }
}

/// The last messages of the user, oldest first.
pub fn last_said(c: &Conversation, count: usize) -> Vec<String> {
    let mut said: Vec<String> = c
        .messages
        .iter()
        .filter(|message| message.role == Role::User)
        .map(Message::received)
        .collect();
    said.split_off(said.len().saturating_sub(count))
}

/// Texts with their number, one per line.
fn numbered(texts: &[String]) -> String {
    if texts.is_empty() {
        return "(none)".into();
    }
    texts
        .iter()
        .enumerate()
        .fold(String::new(), |mut lines, (at, text)| {
            // Writing to a string never fails.
            let _ = writeln!(lines, "{}. {text}", at + 1);
            lines
        })
}
