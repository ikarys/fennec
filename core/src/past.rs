//! What was said in a conversation, handed to an engine that does not know it.

use crate::conversation::{Message, Role};
use crate::prompts::{self, fill};
use crate::text::tail;

/// Most characters handed over: about ten thousand tokens, which leaves room to work in any model we run.
const LONGEST: usize = 30_000;

/// What was said before the message that is being answered, the end of it when it is long. `None` when it is nothing.
pub fn told(messages: &[Message]) -> Option<String> {
    let before = match messages.split_last() {
        Some((last, before)) if last.role == Role::User => before,
        _ => messages,
    };
    let said: Vec<_> = before
        .iter()
        // An answer that only led to a plan says nothing.
        .filter(|message| !message.text.trim().is_empty())
        .map(|message| format!("{}: {}", speaker(message.role), message.text.trim()))
        .collect();
    let log = said.join("\n\n");
    let kept = tail(&log, LONGEST);
    let cut = if kept.len() < log.len() {
        "without its beginning"
    } else {
        "from the start"
    };
    (!log.is_empty()).then(|| fill(prompts::PAST, &[("cut", cut), ("log", kept)]))
}

/// How the model reads who speaks.
fn speaker(role: Role) -> &'static str {
    match role {
        Role::User => "User",
        Role::Agent => "You",
        Role::System => "Fennec",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::step::Step;

    fn message(role: Role, text: &str) -> Message {
        Message {
            role,
            text: text.into(),
            steps: vec![Step::Name("read a".into())],
            took: None,
            at: 1.0,
            mark: None,
            failed: false,
        }
    }

    #[test]
    fn all_is_told_but_the_message_being_answered() {
        let told = told(&[
            message(Role::User, "make b"),
            message(Role::Agent, "done"),
            message(Role::System, "Accepted."),
            message(Role::User, "and c?"),
        ])
        .unwrap();
        assert!(told.contains("User: make b\n\nYou: done\n\nFennec: Accepted."));
        assert!(told.contains("from the start") && !told.contains("and c?"));
    }

    #[test]
    fn a_long_past_loses_its_beginning() {
        let long = "é".repeat(LONGEST);
        let told = told(&[message(Role::User, "first"), message(Role::Agent, &long)]).unwrap();
        assert!(told.contains("without its beginning") && !told.contains("first"));
    }

    #[test]
    fn a_first_message_has_no_past() {
        assert_eq!(told(&[]), None);
        assert_eq!(told(&[message(Role::User, "hi")]), None);
    }
}
