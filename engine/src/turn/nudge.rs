//! What the model is told when its answer did not end well.

use crate::model::{Answer, Ending};

/// It had no room left, in the middle of what it was saying.
const CUT: &str = "Go on exactly where you stopped. Do not repeat what is already written.";
/// It used all its room to think.
const ONLY_THOUGHT: &str =
    "You ran out of room while thinking. Think less: answer now, or use a tool.";
/// The connection was lost.
const BROKEN: &str = "Your answer was interrupted. Go on exactly where it stopped. Do not repeat what is already \
                      written.";
/// It was repeating itself.
const LOOPING: &str = "You were repeating the same text and were stopped. Do not write it again: take another way, or \
                       finish now with what you have.";
/// It said nothing.
const SILENT: &str = "Your answer was empty. Go on with the work, or answer the user.";

/// What to tell the model for it to go on. `None` when there is nothing to add.
pub fn nudge(answer: &Answer) -> Option<&'static str> {
    if !answer.calls.is_empty() {
        return None;
    }
    let is_silent = answer.text.trim().is_empty();
    match answer.ending {
        Ending::Whole => is_silent.then_some(SILENT),
        Ending::Cut if is_silent => Some(ONLY_THOUGHT),
        Ending::Cut => Some(CUT),
        Ending::Broken => Some(BROKEN),
        Ending::Looping => Some(LOOPING),
    }
}
