//! What the user can do to keep a session in order: name it, put it away, delete it.

use serde::Serialize;

use crate::conversation::Conversation;
use crate::text::plural;

/// Where a session stands for who puts things in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Care {
    /// It was put away.
    pub archived: bool,
    /// Why it can be neither put away nor deleted now, "" when it can.
    pub held: &'static str,
    /// What goes with it when it is deleted, and what does not.
    pub loss: String,
}

impl Care {
    /// The care a session can be given.
    pub fn of(c: &Conversation, archived: bool) -> Self {
        let held = c.at_rest().is_err();
        Self {
            archived,
            held: if held {
                "It is under way: stop it first"
            } else {
                ""
            },
            loss: loss(&[c]),
        }
    }
}

/// What is lost with sessions, in words made to be read before they are deleted.
pub fn loss(sessions: &[&Conversation]) -> String {
    let (them, folder) = match sessions {
        [_] => ("it", "folder is"),
        _ => ("them", "folders are"),
    };
    let files = match sessions.iter().map(|c| c.pending.len()).sum() {
        0 => String::new(),
        count => {
            let those = if count == 1 { "it" } else { "them" };
            format!(
                ", and {} the agent made: you did not accept {those}",
                plural(count, "file")
            )
        }
    };
    let kept = if sessions.iter().any(|c| c.source.is_some()) {
        format!(" Your {folder} not touched.")
    } else {
        String::new()
    };
    format!("All that was said in {them} goes{files}. It cannot be brought back.{kept}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::{Change, ChangeKind};

    #[test]
    fn it_says_what_is_lost_and_what_is_not() {
        let mut c = Conversation::new("a".into(), None, 1.0);
        assert_eq!(
            Care::of(&c, false).loss,
            "All that was said in it goes. It cannot be brought back."
        );
        c.source = Some("/h/site".into());
        c.pending = vec![Change::new("x", ChangeKind::Added)];
        assert_eq!(
            Care::of(&c, false).loss,
            "All that was said in it goes, and 1 file the agent made: you did not accept it. \
             It cannot be brought back. Your folder is not touched."
        );
    }

    #[test]
    fn one_that_works_is_left_alone() {
        let mut c = Conversation::new("a".into(), None, 1.0);
        assert_eq!(Care::of(&c, true).held, "");
        c.busy = true;
        assert_ne!(Care::of(&c, true).held, "");
    }
}
