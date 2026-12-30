//! What a turn of the agent did so far, kept while it runs: nothing of it is in the conversation yet.

use crate::machine::Errand;
use crate::reply::showable;
use crate::step::{Detail, Form, Gave, Step, Took, Used};

/// A turn that runs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Live {
    /// What is over, oldest first.
    pub steps: Vec<Step>,
    /// What it says since the last step, as it writes it.
    pub words: String,
    /// What the model is at while nothing of it can be shown, and since when, in Unix seconds.
    pub pending: Option<(Pending, f64)>,
    /// The step that runs.
    pub now: Option<Now>,
    /// The command that waits for the user, while the step that runs waits for it.
    pub asks: Option<Errand>,
    /// Its words are for Fennec alone.
    pub silent: bool,
    /// Since when it runs, in Unix seconds.
    pub since: f64,
    /// Tokens it wrote, and how long that took.
    pub took: Took,
    /// Number of the next step.
    pub next_step: u64,
}

/// What the model does while nothing of it can be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    /// It was asked and has not written anything yet.
    Waiting {
        /// About how many tokens it was given.
        tokens: u64,
    },
    /// It writes what a tool will be given.
    Preparing {
        /// The tool.
        tool: String,
    },
}

/// The step that runs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Now {
    /// The tool, then what it is used on.
    pub what: String,
    /// Since when, in Unix seconds.
    pub since: f64,
    /// What it has to show so far.
    pub printed: String,
}

/// What there is to keep of a step, beside its line.
pub type Shown = (u64, Detail);

impl Live {
    /// A turn that starts now. `next_step` is the number of its first step; the words of a `silent` one are not shown.
    pub fn new(next_step: u64, silent: bool, now: f64) -> Self {
        Self {
            next_step,
            silent,
            since: now,
            ..Self::default()
        }
    }

    /// It says something more.
    pub fn say(&mut self, text: &str) {
        self.pending = None;
        self.words.push_str(text);
    }

    /// The model was given this many tokens, and is waited for.
    pub fn wait(&mut self, tokens: u64, now: f64) {
        self.pending = Some((Pending::Waiting { tokens }, now));
    }

    /// It starts to write what a tool will be given.
    pub fn prepare(&mut self, tool: String, now: f64) {
        self.pending = Some((Pending::Preparing { tool }, now));
    }

    /// It starts to do something. Only a tool ends what it was saying: an answer goes on after a thought.
    pub fn begin(&mut self, what: String, now: f64) {
        self.pending = None;
        if uses_a_tool(&what) {
            self.put_words();
        }
        self.now = Some(Now {
            what,
            since: now,
            printed: String::new(),
        });
    }

    /// What the step that runs has to show so far.
    pub fn print(&mut self, text: String) {
        if let Some(now) = &mut self.now {
            now.printed = text;
        }
    }

    /// The step that ran is over. Gives its number, to keep its detail under.
    pub fn end(&mut self, ms: u64, gave: Gave) -> Option<u64> {
        let now = self.now.take()?;
        let id = self.next_step;
        self.next_step += 1;
        self.steps.push(Step::Used(Used {
            id,
            what: now.what,
            ms,
            gave,
        }));
        Some(id)
    }

    /// The model ended an answer.
    pub fn count(&mut self, tokens: u64, ms: u64) {
        self.took.tokens += tokens;
        self.took.writing += ms;
    }

    /// The turn is over. Its last words go with its answer when it has one. Gives what is left to keep of a step cut
    /// before its end.
    pub fn close(&mut self, answered: bool, now: f64) -> Option<Shown> {
        self.took.ms = millis(self.since, now);
        self.pending = None;
        let cut = self.now.clone().and_then(|step| {
            let id = self.end(millis(step.since, now), Gave::Stopped)?;
            let title = step
                .what
                .split_once(' ')
                .map_or("", |(_, on)| on)
                .to_owned();
            let detail = Detail::new(Form::Output, &step.printed);
            Some((id, Detail { title, ..detail }))
        });
        if answered {
            self.words.clear();
        } else {
            self.put_words();
        }
        cut
    }

    /// Moves what it said among what is over.
    fn put_words(&mut self) {
        let said = std::mem::take(&mut self.words);
        let said = showable(&said);
        if !said.is_empty() && !self.silent {
            self.steps.push(Step::Said { said: said.into() });
        }
    }
}

/// A step of the agent, not of the model alone.
fn uses_a_tool(what: &str) -> bool {
    ![crate::step::THINK, crate::step::COMPACT].contains(&what)
}

/// The time between two moments, in milliseconds.
fn millis(from: f64, to: f64) -> u64 {
    ((to - from).max(0.0) * 1000.0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(words: &str) -> Step {
        Step::Said { said: words.into() }
    }

    #[test]
    fn words_go_among_the_steps_when_a_tool_starts_not_a_thought() {
        let mut live = Live::new(4, false, 10.0);
        live.say("I look");
        live.begin("think".into(), 10.0);
        assert_eq!(live.end(5, Gave::Nothing), Some(4));
        live.say(" at it.");
        live.prepare("read".into(), 10.5);
        live.begin("read a".into(), 11.0);
        assert_eq!(live.pending, None);
        assert_eq!(live.end(6, Gave::Counted { count: 2 }), Some(5));
        assert_eq!(live.steps[1], said("I look at it."));
        live.count(100, 500);
        live.count(50, 500);
        live.say("Done.");
        assert_eq!(live.close(true, 12.5), None);
        assert_eq!(live.steps.len(), 3, "the answer is not a step");
        let took = Took {
            ms: 2500,
            tokens: 150,
            writing: 1000,
        };
        assert_eq!((live.took, live.next_step), (took, 6));
        assert_eq!(live.end(1, Gave::Nothing), None, "nothing ran");
    }

    #[test]
    fn a_turn_cut_in_a_step_keeps_what_it_did_and_said() {
        let mut live = Live::new(0, false, 0.0);
        live.say("I run it. [[NE");
        live.begin("shell sleep 9".into(), 1.0);
        live.print("so far".into());
        let (id, detail) = live.close(false, 3.0).unwrap();
        assert_eq!(id, 0);
        assert_eq!(
            (detail.title.as_str(), detail.text.as_str()),
            ("sleep 9", "so far")
        );
        assert_eq!(live.steps[0], said("I run it."));
        let Step::Used(used) = &live.steps[1] else {
            panic!("a step");
        };
        assert_eq!((used.ms, &used.gave), (2000, &Gave::Stopped));
    }

    #[test]
    fn a_silent_turn_keeps_its_steps_only() {
        let mut live = Live::new(0, true, 0.0);
        live.say("words");
        live.begin("read a".into(), 0.0);
        live.end(1, Gave::Nothing);
        live.say("{}");
        live.close(false, 1.0);
        assert_eq!(live.steps.len(), 1);
    }
}
