//! What the agent did, line by line, and all of it in one line.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::Serialize;

use crate::live::{Live, Pending};
use crate::machine::Errand;
use crate::reply::showable;
use crate::step::{Gave, Step, Took, Used};
use crate::text::{kilo, lasted, plural};
use crate::view::activity::{self, Doing, Kind};

/// Under this, in milliseconds, a step took no time worth telling.
const INSTANT: u64 = 100;

/// What was done for one answer.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Work {
    /// All of it, in a few words.
    pub summary: Vec<Bit>,
    /// Line by line, oldest first.
    pub rows: Vec<Row>,
}

/// What is being done now.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Doings {
    /// Line by line, oldest first. The last one is what happens now.
    pub rows: Vec<Row>,
    /// What happens now, for a line that stands alone.
    pub line: String,
    /// The command that waits for the word of the user.
    pub asks: Option<Errand>,
}

/// One line.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "row", rename_all = "snake_case")]
pub enum Row {
    /// The agent says something.
    Words {
        /// In Markdown.
        text: String,
    },
    /// The agent does something.
    Step(Line),
}

/// The line of a step.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    /// Its number, to ask for its detail. `None` when there is none.
    pub id: Option<u64>,
    /// How it is drawn.
    pub kind: Kind,
    /// Where it stands.
    pub state: State,
    /// What it does, in words.
    pub what: String,
    /// What it is used on, as it was written. "" when the words say it all.
    pub on: String,
    /// What it came to.
    pub gives: Vec<Bit>,
    /// How long it took, "" while it runs.
    pub time: String,
    /// Since when it runs, in Unix seconds, 0 once over.
    pub since: f64,
    /// It is worth being open without being asked.
    pub open: bool,
    /// What it shows so far, while it runs.
    pub printed: String,
}

/// Where a step stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// It runs.
    Now,
    /// It is over.
    Done,
    /// It went wrong.
    Bad,
}

/// A few words, with their colour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bit {
    /// The words.
    pub text: String,
    /// What they mean.
    pub tone: Tone,
}

/// What a few words mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    /// Nothing special.
    Plain,
    /// How many things were done.
    Steps,
    /// How many files were changed.
    Files,
    /// Lines written.
    New,
    /// Lines taken away.
    Gone,
    /// It went wrong.
    Bad,
}

impl Bit {
    /// Words of a colour.
    fn new(tone: Tone, text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tone,
        }
    }

    /// Lines written and taken away.
    fn lines(added: usize, removed: usize) -> impl Iterator<Item = Self> {
        let new = (added > 0).then(|| Self::new(Tone::New, format!("+{added}")));
        let gone = (removed > 0).then(|| Self::new(Tone::Gone, format!("−{removed}")));
        new.into_iter().chain(gone)
    }
}

impl Work {
    /// What was done for an answer. `None` when it only spoke.
    pub fn of(steps: &[Step]) -> Option<Self> {
        (!steps.is_empty()).then(|| Self {
            summary: summary(steps),
            rows: steps.iter().map(Row::of).collect(),
        })
    }
}

impl Doings {
    /// What a turn does now, after what it did.
    pub fn of(live: &Live) -> Self {
        let mut rows: Vec<Row> = live.steps.iter().map(Row::of).collect();
        let words = if live.silent {
            ""
        } else {
            showable(&live.words)
        };
        if !words.is_empty() {
            rows.push(Row::Words { text: words.into() });
        }
        let line = if let Some(now) = &live.now {
            let mut doing = Doing::of(&now.what);
            if live.asks.is_some() {
                doing = doing.waiting();
            }
            rows.push(Row::Step(Line {
                since: now.since,
                // What a command prints is followed. What a model thinks is a draft: only who asks reads it.
                open: !now.printed.is_empty() && doing.kind != Kind::Think,
                printed: now.printed.clone(),
                ..Line::now(doing.kind, doing.during, doing.on.clone())
            }));
            doing.alone()
        } else if let Some((pending, since)) = &live.pending {
            let (kind, doing) = match pending {
                Pending::Waiting { tokens } => (
                    Kind::Think,
                    format!("Waiting for the model, prompt of {} tokens", kilo(*tokens)),
                ),
                Pending::Preparing { tool } => (Kind::Write, activity::preparing(tool).into()),
            };
            rows.push(Row::Step(Line {
                since: *since,
                ..Line::now(kind, &doing, String::new())
            }));
            doing
        } else if words.is_empty() {
            let doing = "Working on it";
            rows.push(Row::Step(Line::now(Kind::Think, doing, String::new())));
            doing.into()
        } else {
            "Writing".into()
        };
        Self {
            rows,
            line,
            asks: live.asks.clone(),
        }
    }
}

impl Row {
    /// The line of something that is over.
    fn of(step: &Step) -> Self {
        match step {
            Step::Said { said } => Self::Words { text: said.clone() },
            Step::Used(used) => Self::Step(Line::of(used)),
            Step::Name(name) => Self::Step(Line::done(None, name)),
        }
    }
}

impl Line {
    /// A step that runs.
    fn now(kind: Kind, what: &str, on: String) -> Self {
        Self {
            id: None,
            kind,
            state: State::Now,
            what: what.into(),
            on,
            gives: Vec::new(),
            time: String::new(),
            since: 0.0,
            open: false,
            printed: String::new(),
        }
    }

    /// A step that is over, whatever it came to.
    fn done(id: Option<u64>, step: &str) -> Self {
        let doing = Doing::of(step);
        Self {
            id,
            state: State::Done,
            ..Self::now(doing.kind, doing.after, doing.on)
        }
    }

    /// A step that is over, with what it came to.
    fn of(used: &Used) -> Self {
        let line = Self::done(Some(used.id), &used.what);
        let failed = failed(&used.gave);
        Self {
            gives: gives(&used.gave, line.kind),
            // What takes no time says nothing.
            time: if used.ms < INSTANT {
                String::new()
            } else {
                lasted(used.ms)
            },
            state: if failed || used.gave == Gave::Refused {
                State::Bad
            } else {
                State::Done
            },
            open: failed,
            ..line
        }
    }
}

/// A command that did not end well by itself. What a tool refuses is not one: the model only asks it another way.
fn failed(gave: &Gave) -> bool {
    match gave {
        Gave::Exit { code } => *code != Some(0),
        Gave::Cut => true,
        _ => false,
    }
}

/// What a step came to, in words.
fn gives(gave: &Gave, kind: Kind) -> Vec<Bit> {
    let one = |tone, text: String| vec![Bit::new(tone, text)];
    match gave {
        Gave::Nothing | Gave::Exit { code: Some(0) } => Vec::new(),
        Gave::Counted { count } if kind == Kind::Search => {
            one(Tone::Plain, format!("{count} found"))
        }
        Gave::Counted { count } => one(Tone::Plain, plural(*count, "line")),
        Gave::Changed { added, removed, .. } => Bit::lines(*added, *removed).collect(),
        Gave::Exit { code: Some(code) } => one(Tone::Bad, format!("failed, exit {code}")),
        Gave::Exit { code: None } => one(Tone::Bad, "failed, killed".into()),
        Gave::Cut => one(Tone::Bad, "ended before its end".into()),
        Gave::Refused => one(Tone::Bad, "not done".into()),
        Gave::Stopped => one(Tone::Plain, "stopped".into()),
    }
}

/// All that was done, in a few words: how many actions, the files changed, what failed. What was thought or said
/// between them is in the list too, and is not one.
fn summary(steps: &[Step]) -> Vec<Bit> {
    let used = || {
        steps.iter().filter_map(|step| match step {
            Step::Used(used) => Some(used),
            _ => None,
        })
    };
    let thought = |what: &str| Doing::of(what).kind == Kind::Think;
    let names = steps.iter().filter(|step| matches!(step, Step::Name(_)));
    let count = names.count() + used().filter(|used| !thought(&used.what)).count();
    let mut said = match (count, used().map(|used| used.ms).sum()) {
        (0, 0) => vec![Bit::new(Tone::Plain, "What it was saying")],
        (0, ms) => vec![Bit::new(Tone::Plain, format!("Thought for {}", lasted(ms)))],
        _ => vec![Bit::new(Tone::Steps, plural(count, "action"))],
    };
    let (mut files, mut added, mut removed) = (HashSet::new(), 0, 0);
    // A command that failed is fixed once the same one ends well.
    let (mut failures, mut broken) = (0, HashMap::new());
    for used in used() {
        match &used.gave {
            // What is written elsewhere, in /tmp for one, is not something to keep.
            Gave::Changed {
                path,
                added: new,
                removed: gone,
            } if Path::new(path).is_relative() => {
                files.insert(path);
                (added, removed) = (added + new, removed + gone);
            }
            Gave::Exit { .. } | Gave::Cut => {
                let failed = failed(&used.gave);
                failures += usize::from(failed);
                broken.insert(&used.what, failed);
            }
            _ => {}
        }
    }
    if !files.is_empty() {
        said.push(Bit::new(Tone::Files, plural(files.len(), "file")));
        said.extend(Bit::lines(added, removed));
    }
    if failures > 0 {
        let still = broken.values().any(|failed| *failed);
        said.push(if still {
            Bit::new(Tone::Bad, format!("{failures} failed"))
        } else {
            Bit::new(Tone::Plain, format!("{failures} failed, then fixed"))
        });
    }
    said
}

/// How long an answer took, and how fast the model wrote on average: "" when it is not known.
pub fn took(took: Option<&Took>) -> (String, String) {
    let Some(took) = took else {
        return Default::default();
    };
    let speed = (took.tokens * 1000).checked_div(took.writing);
    let speed = speed.map_or(String::new(), |speed| format!("{speed} tokens/s"));
    (lasted(took.ms), speed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn used(id: u64, what: &str, gave: Gave) -> Step {
        Step::Used(Used {
            id,
            what: what.into(),
            ms: 1200,
            gave,
        })
    }

    fn exit(code: i32) -> Gave {
        Gave::Exit { code: Some(code) }
    }

    fn changed(path: &str, added: usize, removed: usize) -> Gave {
        Gave::Changed {
            path: path.into(),
            added,
            removed,
        }
    }

    fn texts(bits: &[Bit]) -> Vec<&str> {
        bits.iter().map(|bit| bit.text.as_str()).collect()
    }

    /// The line of a step.
    fn line(row: &Row) -> &Line {
        match row {
            Row::Step(line) => line,
            Row::Words { text } => panic!("words: {text}"),
        }
    }

    #[test]
    fn all_that_was_done_fits_in_one_line() {
        let mut steps = vec![
            used(0, "think", Gave::Nothing),
            Step::Said { said: "So.".into() },
            used(1, "edit /work/a", changed("a", 2, 1)),
            used(2, "edit /work/a", changed("a", 3, 0)),
            used(3, "write /tmp/b", changed("/tmp/b", 9, 0)),
            used(4, "shell npm test", exit(1)),
        ];
        let said = |steps: &[Step]| Work::of(steps).unwrap().summary;
        assert_eq!(
            texts(&said(&steps)),
            ["4 actions", "1 file", "+5", "−1", "1 failed"]
        );
        assert_eq!(said(&steps)[4].tone, Tone::Bad);
        steps.push(used(5, "shell ls", exit(0)));
        assert_eq!(
            texts(&said(&steps))[4],
            "1 failed",
            "another command proves nothing"
        );
        steps.push(used(6, "shell npm test", exit(0)));
        assert_eq!(texts(&said(&steps))[4], "1 failed, then fixed");
        assert_eq!(texts(&said(&steps[..1])), ["Thought for 1.2 s"]);
        assert_eq!(texts(&said(&steps[1..2])), ["What it was saying"]);
        assert_eq!(texts(&said(&[Step::Name("read a".into())])), ["1 action"]);
        assert_eq!(Work::of(&[]), None);
    }

    #[test]
    fn a_line_says_what_the_step_came_to() {
        for (what, gave, said) in [
            ("read a", Gave::Counted { count: 34 }, "34 lines"),
            ("grep a", Gave::Counted { count: 0 }, "0 found"),
            ("shell a", exit(0), ""),
            ("shell a", exit(2), "failed, exit 2"),
            ("shell a", Gave::Exit { code: None }, "failed, killed"),
            ("shell a", Gave::Cut, "ended before its end"),
            ("edit a", Gave::Refused, "not done"),
            ("edit a", changed("a", 1, 2), "+1 −2"),
            ("shell a", Gave::Stopped, "stopped"),
        ] {
            let row = Row::of(&used(7, what, gave));
            let line = line(&row);
            assert_eq!(texts(&line.gives).join(" "), said);
            assert_eq!((line.id, line.time.as_str()), (Some(7), "1.2 s"));
            let failed = said.starts_with("failed") || said.starts_with("ended");
            assert_eq!(line.open, failed, "{said}");
            assert_eq!(line.state == State::Bad, failed || said == "not done");
        }
        let old = Row::of(&Step::Name("read /work/a".into()));
        assert_eq!((line(&old).id, line(&old).on.as_str()), (None, "a"));
    }

    #[test]
    fn what_happens_now_is_the_last_line() {
        let mut live = Live::new(0, false, 5.0);
        assert_eq!(Doings::of(&live).line, "Working on it");
        live.wait(48_300, 5.5);
        let now = Doings::of(&live);
        assert_eq!(now.line, "Waiting for the model, prompt of 48k tokens");
        assert_eq!(line(&now.rows[0]).since, 5.5);
        live.say("I run it. [[NE");
        let now = Doings::of(&live);
        assert_eq!(now.line, "Writing");
        assert_eq!(
            now.rows,
            [Row::Words {
                text: "I run it.".into()
            }]
        );
        live.prepare("shell".into(), 5.8);
        assert_eq!(Doings::of(&live).line, "Writing a command");
        live.begin("shell make".into(), 6.0);
        live.print("one".into());
        let now = Doings::of(&live);
        assert_eq!(
            (now.line.as_str(), now.rows.len()),
            ("Running a command", 2)
        );
        let running = line(&now.rows[1]);
        assert_eq!(
            (running.what.as_str(), running.on.as_str()),
            ("Running", "make")
        );
        assert!(running.open && running.since == 6.0 && running.printed == "one");
        let mut thinking = Live::new(0, false, 5.0);
        thinking.begin("think".into(), 6.0);
        thinking.print("Maybe the tax".into());
        let now = Doings::of(&thinking);
        let draft = line(&now.rows[0]);
        assert!(!draft.open && draft.printed == "Maybe the tax");
        live.silent = true;
        live.end(1, exit(0));
        live.say("{\"goal\"");
        let now = Doings::of(&live);
        assert_eq!(now.rows.len(), 3, "the words said before stay");
        assert_eq!(line(&now.rows[2]).what, "Working on it");
    }

    #[test]
    fn the_speed_is_the_one_of_the_writing_not_of_the_whole_answer() {
        let answer = Took {
            ms: 65_000,
            tokens: 300,
            writing: 2_000,
        };
        assert_eq!(
            took(Some(&answer)),
            ("1 min 5 s".into(), "150 tokens/s".into())
        );
        assert_eq!(took(Some(&Took::default())).1, "");
        assert_eq!(took(None), Default::default());
    }
}
