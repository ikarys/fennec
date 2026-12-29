//! Makes room when the conversation gets too long: the model sums it up, and goes on from the summary.

use std::collections::BTreeSet;

use fennec_core::text::head;
use serde_json::{Value, json};

use crate::model::{Failure, arguments};
use crate::protocol::Work;
use crate::session::entry::Entry;
use crate::session::history;
use crate::tools::args::Args;
use crate::turn::{Failed, Turn};

/// What the model is asked.
const SUM_UP: &str = include_str!("../../prompts/sum_up.md");
/// What it is told when it uses a tool instead.
const NO_TOOLS: &str = "Do not use any tool now. Write only the summary, as asked.";
/// Characters kept of each result, when even the request for a summary does not fit.
const RESULT_KEPT: usize = 400;
/// Tools that change a file.
const WRITERS: [&str; 2] = ["write", "edit"];

impl Turn<'_> {
    /// Replaces the conversation by its summary. False when there is none: the conversation then stays as it is.
    pub(super) fn make_room(&mut self) -> Result<bool, Failed> {
        if matches!(self.session.entries().last(), Some(Entry::Compacted { .. })) {
            return Ok(false);
        }
        let mut messages = history::messages(self.session.entries(), &self.session.pictures());
        let summary = match self.sum_up(&mut messages) {
            Err(Failed::Model(Failure::Full)) => {
                messages.iter_mut().for_each(shorten);
                self.sum_up(&mut messages)
            }
            summary => summary,
        };
        let summary = match summary {
            Ok(Some(summary)) => summary,
            Ok(None) | Err(Failed::Model(_)) => return Ok(false),
            Err(failed) => return Err(failed),
        };
        let text = carry_on(&summary, self.session.entries());
        self.session.append(Entry::Compacted { text })?;
        Ok(true)
    }

    /// Asks for the summary, a second time when the model does something else. The conversation is sent as it is, tools
    /// included, so that the server has almost nothing to read again.
    fn sum_up(&mut self, messages: &mut Vec<Value>) -> Result<Option<String>, Failed> {
        let kept = messages.len();
        for text in [SUM_UP, NO_TOOLS] {
            messages.push(json!({ "role": "user", "content": text }));
            let answer = self.send(messages, Work::Compaction);
            if answer.is_err() {
                messages.truncate(kept);
            }
            let summary = answer?.text;
            if !summary.trim().is_empty() {
                return Ok(Some(summary.trim().into()));
            }
        }
        Ok(None)
    }
}

/// What the model reads instead of the conversation.
fn carry_on(summary: &str, entries: &[Entry]) -> String {
    let changed = changed(entries);
    let changed = if changed.is_empty() {
        "none".into()
    } else {
        changed.into_iter().collect::<Vec<_>>().join(", ")
    };
    let asked = entries.iter().rev().find_map(|entry| match entry {
        Entry::Asked { text } => Some(text.as_str()),
        _ => None,
    });
    format!(
        "[The conversation so far was summed up to make room.]\n\n{summary}\n\nFiles written or edited so far: \
         {changed}\n\nThe last request of the user, word for word:\n<request>\n{}\n</request>\n\nGo on with it from \
         where the summary stops. Do not do again what is done.",
        asked.unwrap_or_default()
    )
}

/// The files changed since the start.
fn changed(entries: &[Entry]) -> BTreeSet<String> {
    let calls = entries.iter().filter_map(|entry| match entry {
        Entry::Answered { calls, .. } => Some(calls),
        _ => None,
    });
    calls
        .flatten()
        .filter(|call| WRITERS.contains(&call.name.as_str()))
        .filter_map(|call| arguments::read(&call.arguments).ok())
        .filter_map(|given| Args::from(given).maybe_text("path").map(str::to_owned))
        .collect()
}

/// Shortens the result of a tool: the longest part of a conversation, and the one a summary needs least.
fn shorten(message: &mut Value) {
    if message["role"] != "tool" {
        return;
    }
    let content = &message["content"];
    let text = content
        .as_str()
        .or_else(|| content[0]["text"].as_str())
        .unwrap_or_default();
    message["content"] = head(text, RESULT_KEPT).into();
}
