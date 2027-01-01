//! Has the commit written by a reader of the real changes: what they hold together, and the message.

use std::path::Path;
use std::sync::Arc;

use fennec_core::changes::ChangeKind;
use fennec_core::conversation::{Conversation, Proposal};
use fennec_core::{prompts, reply};

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::flow::{judge, spawn};
use crate::review::accept;
use crate::review::git::Repository;
use crate::store::now;

/// Last messages of the user that tell what was asked, when there was no plan.
const SAID_KEPT: usize = 4;

/// Writes the proposal at the end of a work, when it can be committed. Without one, the card asks for a message.
pub fn prepare(app: &Fennec, id: &str, done: &str) -> Result<()> {
    let pending = app.store.copies(id).pending();
    let c = app.store.update(id, |c| {
        c.set_pending(pending);
        c.activity = Proposal::WRITING.into();
        c.clone()
    })?;
    if let (Some(repo), false) = (repository(&c), c.pending.is_empty()) {
        // Why there is none does not matter here: the card then lets the user ask for it, or write it.
        let _reason = write(app, id, &c, &repo, done)?;
    }
    Ok(())
}

/// Writes the proposal in the background, when the user asks for it.
pub fn begin(app: &Arc<Fennec>, id: &str) -> Result<()> {
    let c = app.store.get(id)?;
    let repo =
        repository(&c).ok_or_else(|| ApiError::busy("This folder is not in a git repository"))?;
    if c.pending.is_empty() {
        return Err(ApiError::busy("No file waits"));
    }
    app.store.claim(id, Proposal::WRITING)?;
    spawn(app, id, move |app, id| {
        let done = c
            .report
            .as_ref()
            .map(|report| report.summary.clone())
            .unwrap_or_default();
        let written = write(app, id, &c, &repo, &done)?;
        app.store.update(id, |c| {
            c.rest();
            if let Err(reason) = written {
                c.fail(
                    &format!("Could not write the commit message: {reason}"),
                    now(),
                );
            }
        })
    });
    Ok(())
}

/// The repository accepted files would go in.
fn repository(c: &Conversation) -> Option<Repository> {
    Repository::of(Path::new(c.source.as_deref()?))
}

/// Asks for the proposal and keeps it. The inner error is why there is none.
fn write(
    app: &Fennec,
    id: &str,
    c: &Conversation,
    repo: &Repository,
    done: &str,
) -> Result<std::result::Result<(), String>> {
    let copies = app.store.copies(id);
    let asked = c
        .frame
        .as_ref()
        .map(|frame| frame.goal.clone())
        .filter(|goal| !goal.is_empty());
    let asked = asked.unwrap_or_else(|| judge::last_said(c, SAID_KEPT).join("\n"));
    // They will not be in the commit: nothing to read there, and they would take the place of what is.
    let ignored = accept::ignored(repo, &copies, &c.pending);
    let kept = || {
        let pending = c.pending.iter();
        pending.filter(|change| !ignored.contains(&change.path))
    };
    let files: Vec<String> = kept()
        .map(|change| {
            let kind = match change.kind {
                ChangeKind::Added => "added",
                ChangeKind::Modified => "modified",
                ChangeKind::Deleted => "deleted",
            };
            format!("{kind} {}", change.path)
        })
        .collect();
    let diff = judge::cut_diff(
        &copies.base(),
        &copies.work(),
        kept().map(|change| change.path.as_str()),
    );
    let authors: Vec<&str> = c.authors.iter().map(String::as_str).collect();
    let authors = match authors.as_slice() {
        [] => "(not known)".into(),
        authors => authors.join(", "),
    };
    let values = [
        ("asked", asked.as_str()),
        ("authors", &authors),
        (
            "done",
            if done.is_empty() {
                "(nobody summed it up)"
            } else {
                done
            },
        ),
        ("files", &files.join("\n")),
        ("log", &repo.log()),
        ("diff", &diff),
    ];
    let raw = match judge::ask_apart(app, id, &prompts::fill(prompts::COMMIT, &values))? {
        Ok(raw) => raw,
        Err(reason) => return Ok(Err(reason)),
    };
    let trimmed = |key| reply::text(&raw, key).trim().to_owned();
    let proposal = Proposal {
        analysis: trimmed("analysis"),
        message: trimmed("message"),
    };
    if proposal.message.is_empty() {
        return Ok(Err("the answer holds no message".into()));
    }
    app.store.update(id, |c| c.proposal = Some(proposal))?;
    Ok(Ok(()))
}
