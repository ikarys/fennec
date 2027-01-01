//! One turn: the model answers, its tools run, until it has nothing left to do.

mod compaction;
mod nudge;
mod repeats;
pub mod speech;
#[cfg(test)]
mod tests;

use std::io;
use std::thread;
use std::time::{Duration, Instant};

use fennec_core::mcp;
use fennec_core::step::Gave;
use fennec_core::text::shorten;
use serde_json::{Value, json};

use crate::model::{Answer, Call, Ending, Failure, Model, Prompt, arguments};
use crate::protocol::{Report, Work};
use crate::session::Session;
use crate::session::entry::Entry;
use crate::session::history;
use crate::session::tokens::Around;
use crate::tools::args::Args;
use crate::tools::{Output, Toolbox, lent};
use crate::turn::compaction::GO_ON;
use crate::turn::nudge::nudge;
use crate::turn::repeats::{Repeats, Verdict};
use crate::turn::speech::Speech;

/// Most answers in a turn.
const ROUNDS: usize = 200;
/// Times an answer that did not end well is asked to go on.
const GO_ONS: usize = 3;
/// Waits before asking again a server that did not answer.
const RETRIES: [Duration; 3] = if cfg!(test) {
    [Duration::ZERO; 3]
} else {
    [
        Duration::from_secs(1),
        Duration::from_secs(2),
        Duration::from_secs(4),
    ]
};
/// Most tokens in one answer.
const LONGEST_ANSWER: u64 = 32_000;
/// Fewest tokens asked for, however full the model is.
const SHORTEST_ANSWER: u64 = 1_000;
/// Tokens left free, for what is counted wrong.
const MARGIN: u64 = 1_000;
/// What the result of a call starts with when nothing was done.
const REFUSED: &str = "Error: ";
/// Longest line said about a tool.
pub const STEP_WIDTH: usize = 160;

/// Why a turn has no answer.
#[derive(Debug, thiserror::Error)]
pub enum Failed {
    /// The model cannot answer.
    #[error(transparent)]
    Model(#[from] Failure),
    /// The session cannot be written.
    #[error("the session cannot be written: {0}")]
    Disk(#[from] io::Error),
    /// The model said nothing, even when asked again.
    #[error("the model gave an empty answer")]
    Silent,
    /// The model does the same thing again and again.
    #[error("the model was stuck: it kept doing the same thing with the same result")]
    Stuck,
    /// The conversation could not be summed up.
    #[error("the model gave no summary: the conversation stays as it is")]
    Unsummed,
    /// The turn has no end.
    #[error("the work was stopped after {ROUNDS} rounds without an end")]
    Endless,
}

/// From this many tokens on, a model that holds `context` starts to forget: the conversation is summed up.
pub fn tight(context: u64) -> u64 {
    context / 5 * 4
}

/// What a turn works with.
pub struct Turn<'a> {
    /// What answers.
    pub model: &'a dyn Model,
    /// What it can do.
    pub tools: &'a Toolbox,
    /// The standing rules.
    pub rules: &'a str,
    /// Tokens the model holds.
    pub context: u64,
    /// Where all is written down.
    pub session: &'a mut Session,
    /// Hears how it goes.
    pub report: &'a mut dyn FnMut(Report),
    /// Gives the answer to the report that was just made, for the ones that have one.
    pub answer: &'a mut dyn FnMut() -> Value,
}

impl Turn<'_> {
    /// Runs the turn. Gives what the model says at the end, after its last tool.
    pub fn run(&mut self, prompt: &str) -> Result<String, Failed> {
        self.session.close_open_calls()?;
        self.session.append(Entry::Asked {
            text: prompt.into(),
        })?;
        let mut repeats = Repeats::default();
        for _ in 0..ROUNDS {
            let (text, calls) = self.answer()?;
            if calls.is_empty() {
                return Ok(text);
            }
            for call in &calls {
                self.call(call, &mut repeats)?;
            }
            self.listen()?;
        }
        Err(Failed::Endless)
    }

    /// Hears what the user said while the model and its tools worked. It goes at the end of the session: the model server
    /// keeps what it already read.
    fn listen(&mut self) -> Result<(), Failed> {
        (self.report)(Report::Between);
        if let Value::String(text) = (self.answer)() {
            self.session.append(Entry::Asked { text })?;
        }
        Ok(())
    }

    /// One answer, taken to its end however many times it is cut: all it says, and the tools it calls.
    fn answer(&mut self) -> Result<(String, Vec<Call>), Failed> {
        let mut said = String::new();
        let mut go_ons = GO_ONS;
        loop {
            if history::size(self.session.entries(), 0) > tight(self.context) {
                // Without a summary, there is still room for a while.
                self.make_room(GO_ON)?;
            }
            let answer = self.ask()?;
            said.push_str(&answer.text);
            let Some(text) = nudge(&answer) else {
                return Ok((said.trim().into(), answer.calls));
            };
            // The last one is not asked to go on: the next thing it reads is what the user says.
            if go_ons == 0 {
                break;
            }
            go_ons -= 1;
            self.session.append(Entry::Nudged { text: text.into() })?;
        }
        match said.trim() {
            "" => Err(Failed::Silent),
            said => Ok((said.into(), Vec::new())),
        }
    }

    /// Asks the model and writes its answer down. A conversation that does not fit is summed up first.
    fn ask(&mut self) -> Result<Answer, Failed> {
        let mut answer = match self.request() {
            Err(Failed::Model(Failure::Full)) if self.make_room(GO_ON)? => self.request()?,
            asked => asked?,
        };
        let before = self.session.entries().len();
        for (at, call) in answer.calls.iter_mut().enumerate() {
            if call.id.is_empty() {
                call.id = format!("call-{before}-{at}");
            }
            if answer.ending != Ending::Whole && !arguments::are_valid(&call.arguments) {
                call.arguments = arguments::UNFINISHED.into();
            }
        }
        let mut kept = answer.clone();
        for call in &mut kept.calls {
            call.arguments = arguments::sendable(&call.arguments);
        }
        self.session.append(Entry::from(kept))?;
        Ok(answer)
    }

    /// Sends the conversation to the model.
    fn request(&mut self) -> Result<Answer, Failed> {
        let messages = history::messages(self.session.entries(), &self.session.pictures());
        self.send(&messages, Work::Model)
    }

    /// What goes with the conversation in each request.
    fn around(&self) -> Around {
        Around {
            rules: history::estimated(self.rules) as u64,
            tools: history::estimated(&self.tools.described().to_string()) as u64,
        }
    }

    /// Sends messages to the model, again when its server does not answer.
    fn send(&mut self, messages: &[serde_json::Value], work: Work) -> Result<Answer, Failed> {
        let used = history::size(self.session.entries(), 0) + MARGIN;
        let room = self.context.saturating_sub(used);
        let room = room.clamp(SHORTEST_ANSWER, LONGEST_ANSWER);
        let tools = self.tools.described();
        let prompt = Prompt {
            rules: self.rules,
            messages,
            tools: &tools,
            room: u32::try_from(room).unwrap_or(u32::MAX),
        };
        let around = self.around();
        let given = history::size(self.session.entries(), around.total());
        let mut waits = RETRIES.iter();
        loop {
            let started = Instant::now();
            let asked = if work == Work::Model {
                (self.report)(Report::Waiting { tokens: given });
                let mut speech = Speech::default();
                let asked = self
                    .model
                    .answer(&prompt, &mut |piece| speech.hear(piece, self.report));
                let written = asked.as_ref().map_or(0, |answer| answer.tokens.written);
                speech.end(written, self.report);
                asked
            } else {
                self.model.answer(&prompt, &mut |_| ())
            };
            self.spent(work, started);
            match (asked, waits.next()) {
                (Err(Failure::Unreachable(_)), Some(wait)) => thread::sleep(*wait),
                (asked, _) => {
                    let answer = asked?;
                    self.session.count(answer.tokens, around)?;
                    return Ok(answer);
                }
            }
        }
    }

    /// Uses a tool, and tells how it goes.
    fn step(&mut self, tool: &str, args: &Args) -> Output {
        // What goes out of the sandbox is told whole.
        let borrowed = self.tools.borrows(tool);
        // What another program is given says nothing by itself: it is told whole.
        let whole = mcp::parts(tool).is_some() && !args.all().is_empty();
        let whole = whole.then(|| json!(args.all()).to_string());
        let title = whole.as_deref().unwrap_or_else(|| args.subject());
        (self.report)(Report::Step {
            text: shorten(&format!("{tool} {title}"), STEP_WIDTH),
        });
        let started = Instant::now();
        let result = if borrowed {
            self.borrow(tool, args, title)
        } else {
            let mut printed = |text| (self.report)(Report::Printed { text });
            self.tools.run(tool, args, &mut printed)
        };
        let mut output = result.unwrap_or_else(|why| refused(&why));
        self.spent(Work::Tool, started);
        (self.report)(Report::Done {
            ms: millis(started),
            gave: output.gave.clone(),
            detail: output.detail(title),
        });
        output
    }

    /// Has a lent tool used. `title` is what it is given.
    fn borrow(&mut self, tool: &str, args: &Args, title: &str) -> Result<Output, String> {
        (self.report)(Report::Call {
            tool: tool.into(),
            args: args.all().clone(),
        });
        let returned = serde_json::from_value((self.answer)())
            .map_err(|_| format!("{tool} gave no answer."))?;
        let Toolbox { outputs, sees, .. } = self.tools;
        lent::received(returned, &format!("{tool} {title}"), outputs, *sees)
    }

    /// Tells how long some work took.
    fn spent(&mut self, on: Work, since: Instant) {
        (self.report)(Report::Spent {
            on,
            ms: millis(since),
        });
    }

    /// Runs a tool and writes its result down.
    fn call(&mut self, call: &Call, repeats: &mut Repeats) -> Result<(), Failed> {
        let Output {
            mut text, picture, ..
        } = match arguments::read(&call.arguments) {
            Err(why) => refused(&why),
            Ok(given) => self.step(&call.name, &Args::from(given)),
        };
        let verdict = repeats.look(call, &text);
        if verdict == Verdict::Told {
            text.push_str(repeats::TOLD);
        }
        let picture = picture
            .map(|(mime, bytes)| self.session.keep(mime, &bytes))
            .transpose()?;
        self.session.append(Entry::Returned {
            call: call.id.clone(),
            text,
            picture,
        })?;
        match verdict {
            Verdict::Stuck => Err(Failed::Stuck),
            _ => Ok(()),
        }
    }
}

/// What the model reads of a call that was not done.
fn refused(why: &str) -> Output {
    Output {
        gave: Gave::Refused,
        ..Output::from(format!("{REFUSED}{why}"))
    }
}

/// Milliseconds since a moment.
pub fn millis(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}
