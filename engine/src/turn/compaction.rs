//! Makes room when the conversation gets too long: the model sums it up, and goes on from the summary.

use std::collections::BTreeSet;
use std::time::Instant;

use fennec_core::step::{COMPACT, Detail, Form, Gave};
use fennec_core::text::head;
use serde_json::Value;

use crate::model::{Ending, Failure, arguments};
use crate::protocol::{Report, Work};
use crate::session::entry::Entry;
use crate::session::history;
use crate::tools::args::Args;
use crate::turn::{Failed, REFUSED, Turn, millis};

/// What the model is asked.
const SUM_UP: &str = include_str!("../../prompts/sum_up.md");
/// What is added when it did something else, or did not reach the end.
const AGAIN: &str =
    "Do not use any tool now. Write only the summary, as asked, and shorter than usual.";
/// How the model goes on when it was summed up in the middle of a turn.
pub(super) const GO_ON: &str =
    "Go on with it from where the summary stops. Do not do again what is done.";
/// How it goes on when the user asked for the summary, between two requests.
const WAIT: &str =
    "Nothing is left to do for it now. What the user says next comes below: answer that.";
/// Characters kept of each result, when even the request for a summary does not fit.
const RESULT_KEPT: usize = 400;
/// Tools that change a file.
const WRITERS: [&str; 2] = ["write", "edit"];

impl Turn<'_> {
    /// Only sums the conversation up, because the user asked for it.
    pub fn compact(&mut self) -> Result<(), Failed> {
        self.session.close_open_calls()?;
        if self.make_room(WAIT)? {
            Ok(())
        } else {
            Err(Failed::Unsummed)
        }
    }

    /// Replaces the conversation by its summary. False when there is none: the conversation then stays as it is. `then`
    /// tells the model how to go on.
    pub(super) fn make_room(&mut self, then: &str) -> Result<bool, Failed> {
        if matches!(self.session.entries().last(), Some(Entry::Compacted { .. })) {
            return Ok(false);
        }
        (self.report)(Report::Step {
            text: COMPACT.into(),
        });
        let started = Instant::now();
        let summary = self.summary();
        let told = match &summary {
            Ok(Some(summary)) => summary.as_str(),
            _ => "Not summed up: the conversation stays as it is.",
        };
        (self.report)(Report::Done {
            ms: millis(started),
            gave: Gave::Nothing,
            detail: Detail::new(Form::Plain, told),
        });
        let Some(summary) = summary? else {
            return Ok(false);
        };
        let text = carry_on(&summary, self.session.entries(), then);
        self.session.compact(text, self.around())?;
        Ok(true)
    }

    /// The summary of the conversation, `None` when the model cannot give one.
    fn summary(&mut self) -> Result<Option<String>, Failed> {
        let mut messages = history::messages(self.session.entries(), &self.session.pictures());
        let summary = match self.sum_up(&messages) {
            Err(Failed::Model(Failure::Full)) => {
                messages.iter_mut().for_each(shorten);
                self.sum_up(&messages)
            }
            summary => summary,
        };
        match summary {
            Err(Failed::Model(_)) => Ok(None),
            summary => summary,
        }
    }

    /// Asks for the summary, a second time when the model gives none, or only a part of one. The conversation is sent as it is, tools
    /// included, so that the server has almost nothing to read again.
    fn sum_up(&mut self, messages: &[Value]) -> Result<Option<String>, Failed> {
        for asked in [SUM_UP.to_owned(), format!("{SUM_UP}\n{AGAIN}")] {
            let mut messages = messages.to_vec();
            history::say(&mut messages, &asked);
            let answer = self.send(&messages, Work::Compaction)?;
            let summary = answer.text.trim();
            if answer.ending == Ending::Whole && answer.calls.is_empty() && !summary.is_empty() {
                return Ok(Some(summary.into()));
            }
        }
        Ok(None)
    }
}

/// What the model reads instead of the conversation.
fn carry_on(summary: &str, entries: &[Entry], then: &str) -> String {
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
         {changed}\n\nThe last request of the user, word for word:\n<request>\n{}\n</request>\n\n{then}",
        asked.unwrap_or_default()
    )
}

/// The files changed since the start, without the changes that were refused.
pub(super) fn changed(entries: &[Entry]) -> BTreeSet<String> {
    let refused: BTreeSet<&str> = entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Returned { call, text, .. } if text.starts_with(REFUSED) => Some(call.as_str()),
            _ => None,
        })
        .collect();
    let calls = entries.iter().filter_map(|entry| match entry {
        Entry::Answered { calls, .. } => Some(calls),
        _ => None,
    });
    calls
        .flatten()
        .filter(|call| WRITERS.contains(&call.name.as_str()) && !refused.contains(call.id.as_str()))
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
