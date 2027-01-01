//! What an agent does, shown one thing at a time. A program can do several at once; the log of Fennec has one line open.

use std::collections::{HashMap, VecDeque};
use std::time::Instant;

use fennec_core::mcp;
use fennec_core::step::{Detail, Gave};
use fennec_core::text::shorten;
use fennec_engine::protocol::Report;
use fennec_engine::tools::args::Args;
use fennec_engine::turn::{STEP_WIDTH, millis};
use serde_json::json;

use crate::engine::Hear;

/// What a step came to, and how long it took when the program says it.
#[derive(Debug)]
pub struct Outcome {
    /// In milliseconds. Without it, the time it was shown.
    pub ms: Option<u64>,
    /// What it came to.
    pub gave: Gave,
    /// What there is to see of it.
    pub detail: Detail,
}

/// The steps of a turn that are not over for the page.
#[derive(Debug, Default)]
pub struct Steps {
    /// The ones it started that are not shown yet, by name, with their line.
    queued: VecDeque<(String, String)>,
    /// The one that is shown, since when.
    shown: Option<(String, Instant)>,
    /// What came of them, until they are shown.
    outcomes: HashMap<String, Outcome>,
}

impl Steps {
    /// It starts something.
    pub fn start(&mut self, id: &str, line: String) {
        self.queued.push_back((id.into(), line));
    }

    /// Something is over. What was never started is not told.
    pub fn end(&mut self, id: &str, outcome: Outcome) {
        if self.open().any(|open| open == id) {
            self.outcomes.insert(id.into(), outcome);
        }
    }

    /// The one that is shown.
    pub fn shown(&self) -> Option<&str> {
        self.shown.as_ref().map(|(id, _)| id.as_str())
    }

    /// The ones that started and whose end was not shown.
    pub fn open(&self) -> impl Iterator<Item = &str> {
        let queued = self.queued.iter().map(|(id, _)| id.as_str());
        self.shown().into_iter().chain(queued)
    }

    /// Shows them one after the other, as far as they are over. True when it started to show one.
    pub fn advance(&mut self, hear: &mut Hear) -> bool {
        let mut some = false;
        loop {
            if self.shown.is_none() {
                let Some((id, line)) = self.queued.pop_front() else {
                    return some;
                };
                some = true;
                hear(Report::Step {
                    text: shorten(&line, STEP_WIDTH),
                });
                self.shown = Some((id, Instant::now()));
            }
            let over = self.shown.as_ref().map(|(id, _)| id);
            let Some(outcome) = over.and_then(|id| self.outcomes.remove(id)) else {
                return some;
            };
            if let Some((_, since)) = self.shown.take() {
                hear(Report::Done {
                    ms: outcome.ms.unwrap_or_else(|| millis(since)),
                    gave: outcome.gave,
                    detail: outcome.detail,
                });
            }
        }
    }
}

/// What a tool is used on, in a few words.
pub fn title(tool: &str, args: &Args) -> String {
    if mcp::parts(tool).is_some() && !args.all().is_empty() {
        // What another program is given says nothing by itself: it is told whole.
        return json!(args.all()).to_string();
    }
    let brief = args.maybe_text("description").filter(|_| tool == "agent");
    brief.unwrap_or_else(|| args.subject()).to_owned()
}
