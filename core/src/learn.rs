//! Looking for what to keep in earlier sessions. The agent proposes, as under any answer, and the user keeps what they want.

use crate::command::{Piece, Words};
use crate::conversation::{Conversation, Message, Refused, Role};
use crate::prompts::{self, fill};
use crate::text::clip;

/// The most sessions read at once: beyond, too little is left of each one.
const MOST: usize = 10;
/// What is said of too few or too many.
const WRONG_COUNT: Refused = Refused("pick 1 to 10 sessions");
/// The most that is read of all of them, in bytes: about fifteen thousand tokens.
const LONGEST: usize = 60_000;
/// The most that is read of an answer. What the user says counts more.
const LONGEST_ANSWER: usize = 1_200;
/// The most that is read of a request, which may hold a pasted file.
const LONGEST_REQUEST: usize = 4_000;

/// What to ask to find what these sessions have to keep.
pub fn ask(sessions: &[Conversation]) -> Result<Words, Refused> {
    if sessions.is_empty() || sessions.len() > MOST {
        return Err(WRONG_COUNT);
    }
    let each = LONGEST / sessions.len();
    let records: String = sessions
        .iter()
        .map(|c| {
            format!(
                "\n--- Session: {} ---\n{}\n",
                c.title,
                clip(&record(c), each)
            )
        })
        .collect();
    let titles: Vec<String> = sessions.iter().map(|c| format!("“{}”", c.title)).collect();
    Ok(Words {
        text: format!("Find what to keep from {}", titles.join(", ")),
        prompt: vec![Piece {
            text: fill(prompts::LEARN, &[("sessions", &records)]),
            typed: false,
        }],
    })
}

/// What was said in a session, without what was done.
fn record(c: &Conversation) -> String {
    let said = c.messages.iter().filter_map(line);
    said.collect::<Vec<_>>().join("\n\n")
}

/// One message, `None` for what nobody said.
fn line(message: &Message) -> Option<String> {
    let (who, most) = match message.role {
        Role::User => ("User", LONGEST_REQUEST),
        Role::Agent => ("Agent", LONGEST_ANSWER),
        Role::System => return None,
    };
    // As they typed it: the prompt of a command is not their words.
    let text = message.text.trim();
    (!text.is_empty()).then(|| format!("{who}: {}", clip(text, most)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(title: &str, said: &[(Role, &str)]) -> Conversation {
        let mut c = Conversation::new("c_1".into(), None, 1.0);
        c.rename(title).unwrap();
        for (role, text) in said {
            c.say(*role, *text, 1.0);
        }
        c
    }

    #[test]
    fn the_page_shows_the_names_and_the_model_reads_what_was_said() {
        let shop = session(
            "The shop",
            &[
                (Role::User, "No new crate"),
                (Role::System, "Accepted."),
                (Role::Agent, "Fine"),
            ],
        );
        let words = ask(&[shop, session("Images", &[])]).unwrap();
        assert_eq!(words.text, "Find what to keep from “The shop”, “Images”");
        let read = words.received();
        assert!(read.contains("--- Session: The shop ---\nUser: No new crate\n\nAgent: Fine\n"));
        assert!(!read.contains("Accepted."));
    }

    #[test]
    fn long_sessions_share_what_can_be_read_and_keep_their_end() {
        let long: String = (0..9_000).map(|line| format!("line {line}\n")).collect();
        let said = vec![(Role::User, long.as_str()); 20];
        let sessions = vec![session("Long", &said); MOST];
        let read = ask(&sessions).unwrap().received();
        assert!(read.len() < LONGEST * 11 / 10, "{}", read.len());
        assert_eq!(read.matches("line 8999").count(), MOST);
        assert!(ask(&vec![session("One", &[]); MOST + 1]).is_err());
        assert!(ask(&[]).is_err());
    }
}
