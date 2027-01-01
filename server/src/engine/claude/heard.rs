//! What Claude Code says while it works, one JSON line at a time, turned into the reports of an engine.
//!
//! Its format is its own and moves with its versions: what is not known is skipped, and nothing is taken for granted.

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::time::Instant;

use fennec_core::mcp::Lent;
use fennec_core::step::{COMPACT, Detail, Form, Gave};
use fennec_core::text::shorten;
use fennec_engine::model::{Piece, Tokens};
use fennec_engine::protocol::Report;
use fennec_engine::session::tokens::{self, Around};
use fennec_engine::turn::speech::Speech;
use fennec_engine::turn::{STEP_WIDTH, millis};
use serde_json::{Value, json};

use crate::engine::claude::lender::{self, Exited};
use crate::engine::claude::results::{self, Used};
use crate::engine::claude::session::{blocks, is_name, words};
use crate::engine::process::Ended;
use crate::engine::{Hear, Reply};

/// What a turn without a login answers.
pub const SHUT: &str =
    "Claude Code is not logged in, or its login ended: log in from Settings > Models.";
/// Under which session the tokens of its helpers are counted: they are spent, but the conversation does not hold them.
const HELPERS: &str = "helpers";

/// What was heard of a turn so far.
pub struct Heard<'a> {
    /// Where the tokens are counted.
    ledger: &'a Path,
    /// The tools it can borrow.
    lent: &'a [Lent],
    /// Only the summing up was asked for.
    only_sums_up: bool,
    /// Its session.
    session: Option<String>,
    /// The answer being written.
    speech: Speech,
    /// It said something since its last step.
    spoke: bool,
    /// The text that comes is the first of its message.
    opens: bool,
    /// How many tokens the last exchange held.
    holds: u64,
    /// How many it wrote in the message that ends.
    wrote: u64,
    /// The tools it asked for, which are not shown yet: one at a time is.
    queued: VecDeque<Used>,
    /// The one that is shown, since when.
    shown: Option<(Used, Instant)>,
    /// What came of the ones that are not over for the page.
    results: HashMap<String, (Gave, Detail)>,
    /// A lent command that ended.
    exited: Exited,
    /// The last message of a helper that was counted.
    helper: String,
    /// The model that runs, by its full name.
    runs: String,
    /// How many tokens that one holds.
    window: Option<u64>,
    /// It sums up the conversation, since when.
    sums_up: Option<Instant>,
    /// It did sum it up.
    summed_up: bool,
    /// Messages it was given and did not read yet.
    unread: usize,
    /// It has no login.
    shut: bool,
    /// How the turn ended.
    end: Option<Result<String, String>>,
    /// It has nothing more to do.
    over: bool,
}

impl<'a> Heard<'a> {
    /// Hears a turn that starts. `holds` is what its session held until now.
    pub fn new(ledger: &'a Path, lent: &'a [Lent], only_sums_up: bool, holds: u64) -> Self {
        Self {
            ledger,
            lent,
            only_sums_up,
            session: None,
            speech: Speech::default(),
            spoke: false,
            opens: false,
            holds,
            wrote: 0,
            queued: VecDeque::new(),
            shown: None,
            results: HashMap::new(),
            exited: None,
            helper: String::new(),
            runs: String::new(),
            window: None,
            sums_up: None,
            summed_up: false,
            unread: 1,
            shut: false,
            end: None,
            over: false,
        }
    }

    /// It has nothing more to do: its input can be closed, and it leaves.
    pub fn is_over(&self) -> bool {
        self.over
    }

    /// Its session.
    pub fn session(&self) -> Option<&str> {
        self.session.as_deref()
    }

    /// How many tokens its model holds, once it told.
    pub fn window(&self) -> Option<u64> {
        self.window
    }

    /// Reads one line. `say` is how it is answered.
    pub fn line(&mut self, line: &str, hear: &mut Hear, say: &mut dyn FnMut(Value)) {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let of_helper = event["parent_tool_use_id"].is_string();
        match event["type"].as_str() {
            Some("control_request") => self.asked(&event, hear, say),
            Some("assistant") if of_helper => self.helped(&event["message"]),
            _ if of_helper => {}
            Some("system") => self.state(&event, hear),
            Some("stream_event") => self.streamed(&event["event"], hear),
            Some("assistant") => {
                self.shut |= event["error"] == "authentication_failed";
                let used =
                    blocks(&event["message"]["content"]).filter(|one| one["type"] == "tool_use");
                self.queued.extend(used.filter_map(Used::read));
            }
            Some("user") => self.returned(&event, hear, say),
            Some("result") => self.ended(&event, hear),
            _ => {}
        }
    }

    /// The program asks something: a lent tool, or what nobody here can answer.
    fn asked(&mut self, event: &Value, hear: &mut Hear, say: &mut dyn FnMut(Value)) {
        self.advance(hear);
        let id = &event["request_id"];
        let answer = lender::answer(&event["request"], self.lent, hear, &mut self.exited);
        say(
            json!({ "type": "control_response", "response": match answer {
            Some(answer) => json!({ "subtype": "success", "request_id": id, "response": answer }),
            None => json!({ "subtype": "error", "request_id": id, "error": "Not here." }),
        } }),
        );
    }

    /// A helper answered. Nothing of it is shown but what it cost.
    // ponytail: its last message is not told, and what it wrote only at its start: the count is a little low
    fn helped(&mut self, message: &Value) {
        // One message comes in several pieces, each with the same count.
        let id = message["id"].as_str().unwrap_or_default();
        if id != self.helper {
            self.helper = id.into();
            self.count(HELPERS, spent(&message["usage"]));
        }
    }

    /// Something changed in the program.
    fn state(&mut self, event: &Value, hear: &mut Hear) {
        let status = event["status"].as_str();
        match (event["subtype"].as_str(), status) {
            (Some("init"), _) => {
                let id = event["session_id"].as_str().filter(|id| is_name(id));
                self.runs = event["model"].as_str().unwrap_or_default().into();
                self.session = id.map(Into::into).or(self.session.take());
            }
            (Some("status"), Some("requesting")) => {
                self.close_summary(None, hear);
                hear(Report::Waiting { tokens: self.holds });
            }
            (Some("status"), Some("compacting")) if self.shown.is_none() => {
                self.step(COMPACT, hear);
                self.sums_up = Some(Instant::now());
            }
            (Some("compact_boundary"), _) => {
                self.summed_up = true;
                let Some(holds) = event["compact_metadata"]["post_tokens"].as_u64() else {
                    return;
                };
                self.holds = holds;
                if let Some(session) = &self.session {
                    // A count that is not written only makes the page wrong about its room.
                    let _ = tokens::shrink(self.ledger, session, Around::default(), holds);
                }
            }
            _ => {}
        }
    }

    /// A piece of an answer.
    fn streamed(&mut self, event: &Value, hear: &mut Hear) {
        let report = &mut |report| drop(hear(report));
        match event["type"].as_str() {
            Some("message_start") => (self.opens, self.wrote) = (true, 0),
            Some("content_block_start") if event["content_block"]["type"] == "tool_use" => {
                let name = event["content_block"]["name"].as_str().unwrap_or_default();
                self.speech.hear(Piece::Call(results::tool(name)), report);
                self.spoke = false;
            }
            Some("content_block_delta") => {
                let delta = &event["delta"];
                if let Some(thought) = delta["thinking"].as_str() {
                    self.speech.hear(Piece::Thought(thought), report);
                }
                if let Some(text) = delta["text"].as_str() {
                    if self.opens && self.spoke {
                        self.speech.hear(Piece::Text("\n\n"), report);
                    }
                    (self.opens, self.spoke) = (false, true);
                    self.speech.hear(Piece::Text(text), report);
                }
            }
            Some("message_delta") => {
                let tokens = spent(&event["usage"]);
                (self.holds, self.wrote) = (tokens.total(), tokens.written);
                if let Some(session) = self.session.clone() {
                    self.count(&session, tokens);
                }
            }
            Some("message_stop") => {
                std::mem::take(&mut self.speech).end(self.wrote, report);
                self.advance(hear);
            }
            _ => {}
        }
    }

    /// Counts an exchange. One that cannot be written is no reason to lose the answer.
    fn count(&self, session: &str, tokens: Tokens) {
        let _ = tokens::add(self.ledger, session, tokens, Around::default());
    }

    /// Tools gave something, or it read what the user said.
    fn returned(&mut self, event: &Value, hear: &mut Hear, say: &mut dyn FnMut(Value)) {
        let content = &event["message"]["content"];
        if event["isReplay"] == true {
            self.unread = self.unread.saturating_sub(1);
            return;
        }
        if event["isSynthetic"] == true {
            self.close_summary(Some(&words(content)), hear);
            return;
        }
        let results = blocks(content).filter(|one| one["type"] == "tool_result");
        let mut some = false;
        for result in results {
            let id = result["tool_use_id"].as_str().unwrap_or_default();
            let mut known = self
                .queued
                .iter()
                .chain(self.shown.iter().map(|(used, _)| used));
            let Some(used) = known.find(|used| used.id == id) else {
                continue;
            };
            let (mut gave, detail) = used.outcome(result, &event["tool_use_result"]);
            if let Some((_, code)) = self.exited.take_if(|(of, _)| of == id) {
                gave = Gave::Exit { code: Some(code) };
            }
            self.results.insert(id.into(), (gave, detail));
            some = true;
        }
        self.advance(hear);
        if some && self.shown.is_none() {
            let said = hear(Report::Between);
            if let Some(text) = said.as_ref().and_then(Value::as_str) {
                self.unread += 1;
                say(message(text));
            }
        }
    }

    /// Shows the tools one after the other, as their results are there.
    fn advance(&mut self, hear: &mut Hear) {
        loop {
            if self.shown.is_none() {
                let Some(used) = self.queued.pop_front() else {
                    return;
                };
                self.step(&format!("{} {}", used.tool, used.title), hear);
                self.shown = Some((used, Instant::now()));
            }
            let over = self
                .shown
                .as_ref()
                .and_then(|(used, _)| self.results.remove(&used.id));
            let Some((gave, detail)) = over else {
                return;
            };
            if let Some((_, since)) = self.shown.take() {
                hear(Report::Done {
                    ms: millis(since),
                    gave,
                    detail,
                });
            }
        }
    }

    /// Something starts.
    fn step(&mut self, what: &str, hear: &mut Hear) {
        self.spoke = false;
        hear(Report::Step {
            text: shorten(what, STEP_WIDTH),
        });
    }

    /// The summing up is over, with this summary.
    fn close_summary(&mut self, summary: Option<&str>, hear: &mut Hear) {
        if let Some(since) = self.sums_up.take() {
            let told = summary.unwrap_or("Not summed up: the conversation stays as it is.");
            hear(Report::Done {
                ms: millis(since),
                gave: Gave::Nothing,
                detail: Detail::new(Form::Plain, told),
            });
        }
    }

    /// It answered. What it was told meanwhile and did not read yet starts another answer.
    fn ended(&mut self, event: &Value, hear: &mut Hear) {
        self.close_summary(None, hear);
        self.window = event["modelUsage"][&self.runs]["contextWindow"].as_u64();
        let text = event["result"].as_str().unwrap_or_default();
        let failed = event["is_error"] == true || self.only_sums_up && !self.summed_up;
        if failed {
            let errors = blocks(&event["errors"]).filter_map(Value::as_str);
            let errors = errors.collect::<Vec<_>>().join("\n");
            let why = [text, &errors, "Claude Code stopped without an answer"];
            let why = why.into_iter().find(|why| !why.trim().is_empty());
            let why = if self.shut { Some(SHUT) } else { why };
            self.end = Some(Err(why.unwrap_or_default().to_owned()));
        } else if !self.only_sums_up {
            let before = match self.end.take() {
                Some(Ok(before)) if !before.is_empty() => before + "\n\n",
                _ => String::new(),
            };
            self.end = Some(Ok(before + text));
        } else {
            self.end = Some(Ok(String::new()));
        }
        self.over = failed || self.only_sums_up || self.unread == 0;
    }

    /// The answer, once the program ended.
    pub fn reply(self, ended: &Ended, session: Option<String>) -> Reply {
        Reply {
            text: self
                .end
                .filter(|_| self.over)
                .unwrap_or_else(|| Err(ended.why())),
            session,
        }
    }
}

/// What the user says, as the program reads it.
pub fn message(text: &str) -> Value {
    // It would take a text that starts with a `/` for a command of its own.
    let text = if text.starts_with('/') {
        format!(" {text}")
    } else {
        text.to_owned()
    };
    json!({ "type": "user", "message": { "role": "user", "content": text } })
}

/// The tokens of an exchange.
fn spent(usage: &Value) -> Tokens {
    let read = [
        "input_tokens",
        "cache_read_input_tokens",
        "cache_creation_input_tokens",
    ];
    let count = |name: &str| usage[name].as_u64().unwrap_or_default();
    Tokens {
        read: read.into_iter().map(count).sum(),
        written: count("output_tokens"),
    }
}
