//! What was said in a conversation, handed to an engine that does not know it.

use crate::conversation::{Message, Role};
use crate::prompts::{self, fill};
use crate::ran::unread_from;
use crate::text::tail;

/// Most characters handed over: about ten thousand tokens, which leaves room to work in any model we run.
pub(crate) const LONGEST: usize = 30_000;

/// What was said before the message that is being answered, the end of it when it is long. `None` when it is nothing.
pub fn told(messages: &[Message]) -> Option<String> {
    let before = match messages.split_last() {
        Some((last, before)) if last.role == Role::User => before,
        _ => messages,
    };
    // What the user ran since goes with that message: it is not told twice.
    let apart = match before.len() < messages.len() {
        true => unread_from(messages),
        false => messages.len(),
    };
    let said: Vec<_> = before
        .iter()
        .enumerate()
        .filter(|(at, message)| *at < apart || message.ran.is_none())
        .map(|(_, message)| message)
        // An answer that only led to a plan says nothing.
        .filter(|message| !message.text.trim().is_empty())
        .map(|message| {
            let (who, aside) = (speaker(message.role), &message.aside);
            format!("{who}: {aside}{}", message.received().trim())
        })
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
    use crate::ran::{End, Ran};
    use crate::step::Step;

    fn message(role: Role, text: &str) -> Message {
        Message {
            steps: vec![Step::Name("read a".into())],
            ..Message::new(role, text, 1.0)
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
    fn a_command_of_the_user_is_told_unless_it_goes_with_the_message() {
        let mut ran = Ran::new("~/shop".into(), 0, End::Running);
        ran.finish("ok", End::Code(0));
        let run = |name| Message {
            ran: Some(ran.clone()),
            ..message(Role::System, name)
        };
        let mut said = vec![run("one"), message(Role::User, "go"), run("two")];
        assert!(told(&said).unwrap().contains("$ two\nok\n[done]"));
        said.push(message(Role::User, "and?"));
        let told = told(&said).unwrap();
        assert!(told.contains("$ one") && !told.contains("$ two"));
    }

    #[test]
    fn a_first_message_has_no_past() {
        assert_eq!(told(&[]), None);
        assert_eq!(told(&[message(Role::User, "hi")]), None);
    }
}
