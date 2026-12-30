//! Tells what the model writes while it writes it.
//!
//! A fast model writes hundreds of pieces a second: they are told in groups.

use std::time::{Duration, Instant};

use fennec_core::step::{Detail, Form, Gave, THINK};
use fennec_core::text::tail;

use crate::model::Piece;
use crate::protocol::Report;
use crate::turn::millis;

/// Time between two pieces of what it says.
const WORDS: Duration = Duration::from_millis(50);
/// Time between two looks at what it thinks.
const THOUGHTS: Duration = Duration::from_millis(200);
/// Characters of its thoughts told while it thinks.
const LAST: usize = 2000;

/// One answer being written.
pub struct Speech<'a> {
    /// Hears it.
    report: &'a mut dyn FnMut(Report),
    /// What it says that was not told yet.
    words: String,
    /// What it thinks, until it says or does something.
    thought: String,
    /// When it started to think.
    thinks: Option<Instant>,
    /// When something was last told.
    told: Instant,
    /// When the first piece came.
    first: Option<Instant>,
}

impl<'a> Speech<'a> {
    /// Waits for the first piece.
    pub fn new(report: &'a mut dyn FnMut(Report)) -> Self {
        Self {
            report,
            words: String::new(),
            thought: String::new(),
            thinks: None,
            told: Instant::now(),
            first: None,
        }
    }

    /// Takes a piece.
    pub fn hear(&mut self, piece: Piece<'_>) {
        self.first.get_or_insert_with(Instant::now);
        match piece {
            Piece::Thought(part) => self.think(part),
            Piece::Text(part) => {
                self.end_thought();
                self.words.push_str(part);
                if self.told.elapsed() >= WORDS {
                    self.tell_words();
                }
            }
            Piece::Call(tool) => {
                self.end_thought();
                self.tell_words();
                (self.report)(Report::Preparing { tool: tool.into() });
            }
        }
    }

    /// The answer is over. `tokens` were written, 0 when nobody counted them.
    pub fn end(mut self, tokens: u64) {
        self.end_thought();
        self.tell_words();
        if let Some(first) = self.first.filter(|_| tokens > 0) {
            (self.report)(Report::Wrote {
                tokens,
                ms: millis(first),
            });
        }
    }

    /// Takes a piece of a thought. Models that do not think send a few empty lines in its place.
    fn think(&mut self, part: &str) {
        self.thought.push_str(part);
        if self.thinks.is_none() {
            if self.thought.trim().is_empty() {
                return;
            }
            self.tell_words();
            self.thinks = Some(Instant::now());
            (self.report)(Report::Step { text: THINK.into() });
        } else if self.told.elapsed() < THOUGHTS {
            return;
        }
        self.told = Instant::now();
        (self.report)(Report::Printed {
            text: tail(&self.thought, LAST).into(),
        });
    }

    /// Tells the whole thought once it is over.
    fn end_thought(&mut self) {
        let thought = std::mem::take(&mut self.thought);
        if let Some(started) = self.thinks.take() {
            (self.report)(Report::Done {
                ms: millis(started),
                gave: Gave::Nothing,
                detail: Detail::new(Form::Thought, thought.trim()),
            });
        }
    }

    /// Tells the words that wait.
    fn tell_words(&mut self) {
        if !self.words.is_empty() {
            self.told = Instant::now();
            (self.report)(Report::Said {
                text: std::mem::take(&mut self.words),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is told of these pieces.
    fn told(pieces: &[Piece<'_>], tokens: u64) -> Vec<Report> {
        let mut told = Vec::new();
        let mut report = |report| told.push(report);
        let mut speech = Speech::new(&mut report);
        for piece in pieces {
            speech.hear(*piece);
        }
        speech.end(tokens);
        told
    }

    #[test]
    fn a_thought_is_a_step_and_words_are_grouped() {
        let pieces = [
            Piece::Thought("\n"),
            Piece::Thought("hm"),
            Piece::Thought(" yes"),
            Piece::Text("one "),
            Piece::Text("two"),
            Piece::Call("read"),
        ];
        let told = told(&pieces, 7);
        let [
            Report::Step { text },
            Report::Printed { .. },
            Report::Done { detail, .. },
            Report::Said { text: said },
            Report::Preparing { tool },
            Report::Wrote { tokens: 7, .. },
        ] = told.as_slice()
        else {
            panic!("{told:?}");
        };
        assert_eq!(
            [text, &detail.text, said, tool],
            ["think", "hm yes", "one two", "read"]
        );
    }

    #[test]
    fn an_empty_thought_is_not_one() {
        let told = told(&[Piece::Thought("\n\n"), Piece::Text("hi")], 0);
        assert_eq!(told, [Report::Said { text: "hi".into() }]);
    }

    #[test]
    fn a_long_answer_is_told_before_its_end() {
        let mut told = 0;
        let mut report = |_| told += 1;
        let mut speech = Speech::new(&mut report);
        for _ in 0..6 {
            speech.hear(Piece::Text("word "));
            std::thread::sleep(Duration::from_millis(20));
        }
        speech.end(0);
        assert!((2..=3).contains(&told), "{told}");
    }
}
