//! What Codex says while it works, one JSON line at a time, turned into the reports of an engine.
//!
//! Its format is its own and moves with its versions: what is not known is skipped, and nothing is taken for granted.
//! Its helpers speak on the same line, each in a session of its own: only what they cost is heard.

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use fennec_core::mcp::Lent;
use fennec_core::step::{Detail, Form, Gave};
use fennec_core::text::tail;
use fennec_engine::model::{Piece, Tokens};
use fennec_engine::protocol::Report;
use fennec_engine::session::tokens::{self, Around};
use fennec_engine::turn::millis;
use fennec_engine::turn::speech::Speech;
use serde_json::Value;

use crate::engine::agent::lend;
use crate::engine::agent::session::{blocks, is_name};
use crate::engine::agent::steps::{Outcome, Steps};
use crate::engine::codex::command::PROFILE;
use crate::engine::codex::{results, wire};
use crate::engine::process::Ended;
use crate::engine::{Hear, Reply};

/// What a turn without a login answers.
pub const SHUT: &str = "Codex is not logged in, or its login ended: log in from Settings > Agents.";
/// What a turn answers when Codex did not take the walls it was given: its commands could read the login.
pub const OPEN: &str = "Codex did not keep to the sandbox Fennec gave it, so nothing was asked of \
                        it. This version may not be supported yet.";
/// Under which session the tokens of its helpers are counted: they are spent, but the conversation does not hold them.
const HELPERS: &str = "helpers";
/// Time between two looks at what a command prints.
const PRINTS: Duration = Duration::from_millis(200);
/// Bytes kept of what a command printed so far.
const LAST: usize = 20_000;

/// What a turn asks.
#[derive(Debug)]
pub struct Asked<'a> {
    /// The request that opens its session.
    pub open: Value,
    /// What to say, `None` to sum the session up.
    pub prompt: Option<String>,
    /// How long it thinks, "" for its usual effort.
    pub effort: &'a str,
    /// The tools it can borrow.
    pub lent: &'a [Lent],
    /// How many tokens its session held until now.
    pub holds: u64,
}

/// What was heard of a turn so far.
pub struct Heard<'a> {
    /// Where the tokens are counted.
    ledger: &'a Path,
    /// What it asks.
    asked: Asked<'a>,
    /// Its session, once it is open.
    thread: Option<String>,
    /// The turn that runs.
    turn: Option<String>,
    /// A turn started: the session has something to go on from.
    started: bool,
    /// The answer being written.
    speech: Speech,
    /// When that answer started, and how long it took once it is known.
    wrote: (Option<Instant>, Option<u64>),
    /// It said something since its last step.
    spoke: bool,
    /// The message or the thought that runs came in pieces.
    streamed: bool,
    /// It showed what it thinks.
    thought: bool,
    /// Its last message.
    answer: String,
    /// What it does, for the page.
    steps: Steps,
    /// What the commands that run printed so far.
    running: HashMap<String, String>,
    /// When what a command prints was last told.
    printed: Option<Instant>,
    /// The codes of the lent commands that ended.
    exits: HashMap<String, i32>,
    /// It used a tool since its last exchange.
    used: bool,
    /// What was said during the turn, by request, until Codex took it.
    said: HashMap<u64, String>,
    /// What it did not take: the turn was over.
    late: Vec<String>,
    /// The number of the next request.
    next: u64,
    /// How many tokens its model holds.
    window: Option<u64>,
    /// It did sum the session up.
    summed_up: bool,
    /// How the turn ended.
    end: Option<Result<String, String>>,
    /// It has nothing more to do.
    over: bool,
}

impl<'a> Heard<'a> {
    /// Hears a turn that starts.
    pub fn new(ledger: &'a Path, asked: Asked<'a>) -> Self {
        Self {
            ledger,
            asked,
            thread: None,
            turn: None,
            started: false,
            speech: Speech::default(),
            wrote: (None, None),
            spoke: false,
            streamed: false,
            thought: false,
            answer: String::new(),
            steps: Steps::default(),
            running: HashMap::new(),
            printed: None,
            exits: HashMap::new(),
            used: false,
            said: HashMap::new(),
            late: Vec::new(),
            next: wire::FIRST_WORDS,
            window: None,
            summed_up: false,
            end: None,
            over: false,
        }
    }

    /// It has nothing more to do: its input can be closed, and it leaves.
    pub fn is_over(&self) -> bool {
        self.over
    }

    /// Its session, once there is something in it.
    pub fn session(&self) -> Option<&str> {
        self.thread.as_deref().filter(|_| self.started)
    }

    /// How many tokens its model holds, once it told.
    pub fn window(&self) -> Option<u64> {
        self.window
    }

    /// Reads one line. `say` is how it is answered.
    pub fn line(&mut self, line: &str, hear: &mut Hear, say: &mut dyn FnMut(Value)) {
        let Ok(told) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let params = &told["params"];
        match (told["method"].as_str(), &told["id"]) {
            (None, id) => self.answered(id.as_u64(), &told, say),
            (Some(method), Value::Null) => {
                let thread = params["threadId"].as_str();
                if thread.is_some() && thread == self.thread.as_deref() {
                    self.event(method, params, hear, say);
                } else if self.started && method == "thread/tokenUsage/updated" {
                    // A helper: nothing of it is shown but what it cost.
                    self.count(HELPERS, spent(&params["tokenUsage"]["last"]).0);
                }
            }
            (Some("item/tool/call"), id) => say(self.lend(id, params, hear)),
            (Some(_), id) => say(wire::refused(id)),
        }
    }

    /// It answers one of our requests.
    fn answered(&mut self, id: Option<u64>, told: &Value, say: &mut dyn FnMut(Value)) {
        let Some(id) = id else { return };
        let error = &told["error"];
        if let Some(text) = self.said.remove(&id) {
            if error.is_object() {
                self.late.push(text);
                self.go_on(say);
            }
            return;
        }
        if error.is_object() {
            return self.fail(why(error));
        }
        match id {
            wire::HELLO => {
                say(wire::greeted());
                say(self.asked.open.take());
            }
            wire::OPEN => self.opened(&told["result"], say),
            _ => {}
        }
    }

    /// The session is open: the turn can start, when the walls are there.
    fn opened(&mut self, told: &Value, say: &mut dyn FnMut(Value)) {
        if told["activePermissionProfile"]["id"] != PROFILE {
            return self.fail(OPEN.into());
        }
        let Some(thread) = told["thread"]["id"].as_str().filter(|id| is_name(id)) else {
            return self.fail("Codex did not open a session.".into());
        };
        say(match &self.asked.prompt {
            Some(prompt) => wire::turn(thread, prompt, self.asked.effort),
            None => wire::sum_up(thread),
        });
        self.thread = Some(thread.into());
    }

    /// Something happened in its session.
    fn event(&mut self, method: &str, params: &Value, hear: &mut Hear, say: &mut dyn FnMut(Value)) {
        let item = &params["item"];
        match method {
            "turn/started" => {
                self.turn = params["turn"]["id"].as_str().map(Into::into);
                self.started = true;
                self.wait(hear);
            }
            "item/started" => self.starts(item, hear),
            "item/completed" => self.ends(item, hear, say),
            "item/agentMessage/delta" => self.write(Piece::Text(delta(params)), hear),
            "item/reasoning/summaryTextDelta" | "item/reasoning/textDelta" => {
                self.write(Piece::Thought(delta(params)), hear);
            }
            "item/reasoning/summaryPartAdded" if self.streamed => {
                self.write(Piece::Thought("\n\n"), hear);
            }
            "item/commandExecution/outputDelta" => self.prints(params, hear),
            "thread/tokenUsage/updated" => self.exchanged(&params["tokenUsage"], hear, say),
            "turn/completed" => self.ended(&params["turn"], hear, say),
            _ => {}
        }
    }

    /// The model was asked, and has not written anything yet.
    fn wait(&self, hear: &mut Hear) {
        hear(Report::Waiting {
            tokens: self.asked.holds,
        });
    }

    /// A piece of an answer.
    fn write(&mut self, piece: Piece<'_>, hear: &mut Hear) {
        self.streamed = true;
        self.wrote.0.get_or_insert_with(Instant::now);
        if matches!(piece, Piece::Thought(_)) {
            if self.steps.shown().is_some() {
                // A thought is a step, and one is open: a command already runs while the rest of the answer comes.
                return;
            }
            self.thought = true;
        }
        self.speech.hear(piece, &mut |report| drop(hear(report)));
    }

    /// It starts to say, to think or to do something.
    fn starts(&mut self, item: &Value, hear: &mut Hear) {
        if is_told(item) {
            self.streamed = false;
            if item["type"] == "agentMessage" && self.spoke {
                self.write(Piece::Text("\n\n"), hear);
                self.streamed = false;
            }
            return;
        }
        if item["type"] == "commandExecution"
            && let Some(id) = item["id"].as_str()
        {
            self.running.insert(id.into(), String::new());
        }
        self.show(item, hear);
    }

    /// It is done with something.
    fn ends(&mut self, item: &Value, hear: &mut Hear, say: &mut dyn FnMut(Value)) {
        if is_told(item) {
            let thinks = item["type"] == "reasoning";
            let text = if thinks {
                let parts = blocks(&item["summary"]).filter_map(Value::as_str);
                parts.collect::<Vec<_>>().join("\n\n")
            } else {
                item["text"].as_str().unwrap_or_default().to_owned()
            };
            if !self.streamed && !text.is_empty() {
                self.write(
                    if thinks {
                        Piece::Thought(&text)
                    } else {
                        Piece::Text(&text)
                    },
                    hear,
                );
            }
            if !thinks {
                (self.spoke, self.answer) = (true, text);
            }
            return;
        }
        let id = item["id"].as_str().unwrap_or_default();
        self.running.remove(id);
        self.summed_up |= item["type"] == "contextCompaction";
        let exit = self.exits.remove(id);
        // One that was left behind, or that said nothing when it started, is shown now.
        let steps = self.show(item, hear);
        for (step, mut outcome) in steps.into_iter().zip(results::outcomes(item, exit)) {
            outcome.detail.title = step.title;
            self.steps.end(&step.id, outcome);
        }
        self.steps.advance(hear);
        // Before the exchange is counted: the next one starts right after.
        self.between(hear, say);
    }

    /// Shows what an item does, unless it is there already.
    fn show(&mut self, item: &Value, hear: &mut Hear) -> Vec<results::Shown> {
        let steps = results::shown(item);
        for step in &steps {
            if self.steps.open().any(|open| open == step.id) {
                continue;
            }
            if item["type"] != "contextCompaction" {
                self.used = true;
            }
            self.stop_writing();
            std::mem::take(&mut self.speech).end(0, &mut |report| drop(hear(report)));
            self.steps.start(&step.id, step.line());
            self.spoke = false;
        }
        self.steps.advance(hear);
        steps
    }

    /// The model wrote all it had to: what it asked for runs now.
    fn stop_writing(&mut self) {
        let (since, took) = &mut self.wrote;
        *took = took.or_else(|| since.map(millis));
    }

    /// A command prints.
    fn prints(&mut self, params: &Value, hear: &mut Hear) {
        let id = params["itemId"].as_str().unwrap_or_default();
        let Some(printed) = self.running.get_mut(id) else {
            return;
        };
        printed.push_str(delta(params));
        if printed.len() > 2 * LAST {
            *printed = tail(printed, LAST).to_owned();
        }
        let waits = self.printed.is_some_and(|last| last.elapsed() < PRINTS);
        if self.steps.shown() == Some(id) && !waits {
            self.printed = Some(Instant::now());
            hear(Report::Printed {
                text: tail(printed, LAST).into(),
            });
        }
    }

    /// An exchange with the model is over, and so are the tools it asked for.
    fn exchanged(&mut self, usage: &Value, hear: &mut Hear, say: &mut dyn FnMut(Value)) {
        self.window = usage["modelContextWindow"].as_u64().or(self.window);
        // Before a turn, it only tells again what the session held.
        let Some(thread) = self.thread.clone().filter(|_| self.started) else {
            return;
        };
        let last = &usage["last"];
        let (tokens, hidden) = spent(last);
        self.asked.holds = last["totalTokens"].as_u64().unwrap_or(tokens.total());
        if tokens.total() == 0 {
            // A count that is not written only makes the page wrong about its room.
            let _ = tokens::shrink(self.ledger, &thread, Around::default(), self.asked.holds);
        } else {
            self.count(&thread, tokens);
        }
        self.stop_writing();
        std::mem::take(&mut self.speech).end(0, &mut |report| drop(hear(report)));
        let hidden = if self.thought { 0 } else { hidden };
        let written = tokens.written.saturating_sub(hidden);
        if let (_, Some(ms)) = std::mem::take(&mut self.wrote)
            && written > 0
        {
            hear(Report::Wrote {
                tokens: written,
                ms,
            });
        }
        self.thought = false;
        self.leave_behind(hear);
        self.between(hear, say);
    }

    /// Its tools are done and the model goes on: it is told what the user said meanwhile.
    fn between(&mut self, hear: &mut Hear, say: &mut dyn FnMut(Value)) {
        if self.steps.shown().is_some() || !std::mem::take(&mut self.used) {
            return;
        }
        let said = hear(Report::Between);
        let text = said.as_ref().and_then(Value::as_str);
        if let (Some(text), Some(thread), Some(turn)) = (text, &self.thread, &self.turn) {
            say(wire::steer(self.next, thread, turn, text));
            self.said.insert(self.next, text.into());
            self.next += 1;
        }
        self.wait(hear);
    }

    /// Ends the steps of the commands that still run: the model goes on without waiting for them. One that ends later is
    /// shown again, with what it came to.
    fn leave_behind(&mut self, hear: &mut Hear) {
        for (id, printed) in self.running.drain() {
            let detail = Detail::new(Form::Output, &format!("{printed}\n(It still runs.)"));
            self.steps.end(
                &id,
                Outcome {
                    ms: None,
                    gave: Gave::Nothing,
                    detail,
                },
            );
        }
        self.steps.advance(hear);
    }

    /// Counts an exchange. One that cannot be written is no reason to lose the answer.
    fn count(&self, session: &str, tokens: Tokens) {
        let _ = tokens::add(self.ledger, session, tokens, Around::default());
    }

    /// It asks for a lent tool.
    fn lend(&mut self, id: &Value, params: &Value, hear: &mut Hear) -> Value {
        // A helper can ask for one too: it has no step of its own.
        let tool = params["tool"].as_str().unwrap_or_default();
        let returned = lend::used(tool, &params["arguments"], self.asked.lent, hear);
        if let (Some(call), Some(code)) = (params["callId"].as_str(), returned.exit) {
            self.exits.insert(call.into(), code);
        }
        wire::given(id, &returned)
    }

    /// The turn is over. What was said too late for it starts another.
    fn ended(&mut self, turn: &Value, hear: &mut Hear, say: &mut dyn FnMut(Value)) {
        self.turn = None;
        self.stop_writing();
        std::mem::take(&mut self.speech).end(0, &mut |report| drop(hear(report)));
        let answer = std::mem::take(&mut self.answer);
        if turn["status"] != "completed" {
            return self.fail(why(&turn["error"]));
        }
        if self.asked.prompt.is_none() {
            if !self.summed_up {
                return self.fail("Codex did not sum the conversation up.".into());
            }
        } else if answer.is_empty() {
            return self.fail("Codex stopped without an answer.".into());
        }
        let before = match self.end.take() {
            Some(Ok(before)) => before + "\n\n",
            _ => String::new(),
        };
        self.end = Some(Ok(before + &answer));
        self.go_on(say);
    }

    /// Once no turn runs and everything it was told is taken or not, says what is left, or ends.
    fn go_on(&mut self, say: &mut dyn FnMut(Value)) {
        if self.turn.is_some() || self.end.is_none() || !self.said.is_empty() {
            return;
        }
        let late = std::mem::take(&mut self.late).join("\n\n");
        match &self.thread {
            Some(thread) if !late.is_empty() => say(wire::turn(thread, &late, self.asked.effort)),
            _ => self.over = true,
        }
    }

    /// There is no answer.
    fn fail(&mut self, why: String) {
        self.end = Some(Err(why));
        self.over = true;
    }

    /// The answer, once the program ended.
    pub fn reply(self, ended: &Ended, session: Option<String>) -> Reply {
        let end = self.end.filter(|_| self.over);
        Reply {
            text: end.unwrap_or_else(|| Err(ended.why())),
            session,
        }
    }
}

/// Whether an item is something it says or thinks, and not something it does.
fn is_told(item: &Value) -> bool {
    item["type"] == "agentMessage" || item["type"] == "reasoning"
}

/// The piece of text of an event.
fn delta(params: &Value) -> &str {
    params["delta"].as_str().unwrap_or_default()
}

/// The tokens of an exchange, and how many of them are thoughts.
fn spent(usage: &Value) -> (Tokens, u64) {
    let count = |name: &str| usage[name].as_u64().unwrap_or_default();
    let tokens = Tokens {
        read: count("inputTokens"),
        written: count("outputTokens"),
        reused: Some(count("cachedInputTokens")),
    };
    (tokens, count("reasoningOutputTokens"))
}

/// Why it has no answer, in its words when it has some.
fn why(error: &Value) -> String {
    let info = &error["codexErrorInfo"];
    let status = info.as_object().and_then(|info| info.values().next());
    if info == "unauthorized" || status.is_some_and(|one| one["httpStatusCode"] == 401) {
        return SHUT.into();
    }
    let told = error["message"].as_str().unwrap_or_default();
    // What its server answers comes as it is.
    let inner: Value = serde_json::from_str(told).unwrap_or_default();
    let told = inner["error"]["message"].as_str().unwrap_or(told);
    if told.trim().is_empty() {
        "Codex stopped without an answer.".into()
    } else {
        told.into()
    }
}
