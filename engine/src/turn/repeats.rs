//! Sees a model that uses the same tool the same way, with the same result.

use crate::model::Call;

/// Times in a row after which the model is told.
const TELL: usize = 3;
/// Times in a row after which the turn is stopped.
const STOP: usize = 8;
/// What it is told, after the result.
pub const TOLD: &str = "\n\n[Same call, same result, several times in a row. Doing it again will not help: take another way, or \
                        tell the user what blocks you.]";

/// What to do of a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing.
    Fine,
    /// Tell the model.
    Told,
    /// Stop.
    Stuck,
}

/// The last call, and how many times it came.
#[derive(Debug, Default)]
pub struct Repeats {
    /// The tool, what it was given, its result.
    last: (String, String, String),
    /// Times in a row.
    count: usize,
}

impl Repeats {
    /// Looks at a call and its result.
    pub fn look(&mut self, call: &Call, result: &str) -> Verdict {
        let (name, arguments, text) = &self.last;
        if *name == call.name && *arguments == call.arguments && text == result {
            self.count += 1;
        } else {
            self.last = (call.name.clone(), call.arguments.clone(), result.into());
            self.count = 1;
        }
        match self.count {
            ..TELL => Verdict::Fine,
            TELL..STOP => Verdict::Told,
            _ => Verdict::Stuck,
        }
    }
}
