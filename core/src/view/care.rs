//! What the user can do to keep a session in order: name it, put it away, delete it.

use std::collections::BTreeSet;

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

/// What it takes to put a project away or to remove it: it is made of its sessions, and goes with them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Leaving {
    /// Why it can be neither put away nor removed now, "" when it can.
    pub held: &'static str,
    /// What goes with it when it is removed, and what does not.
    pub loss: String,
}

impl Leaving {
    /// The end of a project that holds these sessions, `archived` of them being out of sight.
    pub fn of(sessions: &[&Conversation], archived: usize) -> Self {
        let held = sessions.iter().any(|c| c.at_rest().is_err());
        let hidden = match archived {
            0 => String::new(),
            count => format!(", {count} of them archived"),
        };
        let count = plural(sessions.len(), "session");
        Self {
            held: if held {
                "One of its sessions is under way: stop it first"
            } else {
                ""
            },
            loss: format!(
                "It goes with {count}{hidden}, and with its totals of time and tokens. {}",
                loss(sessions)
            ),
        }
    }
}

/// What is lost with sessions, in words made to be read before they are deleted.
pub fn loss(sessions: &[&Conversation]) -> String {
    let them = if sessions.len() == 1 { "it" } else { "them" };
    let folders: BTreeSet<&String> = sessions.iter().filter_map(|c| c.source.as_ref()).collect();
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
    let kept = match folders.len() {
        0 => "",
        1 => " Your folder is not touched.",
        _ => " Your folders are not touched.",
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
    fn a_project_goes_with_all_its_sessions_and_leaves_the_folder() {
        let session = |id: &str| Conversation::new(id.into(), Some("/h/site".into()), 1.0);
        let (a, mut b) = (session("a"), session("b"));
        assert_eq!(
            Leaving::of(&[&a, &b], 1),
            Leaving {
                held: "",
                loss:
                    "It goes with 2 sessions, 1 of them archived, and with its totals of time and tokens. \
                       All that was said in them goes. \
                       It cannot be brought back. Your folder is not touched."
                        .into(),
            }
        );
        b.busy = true;
        assert_ne!(Leaving::of(&[&a, &b], 0).held, "");
    }

    #[test]
    fn one_that_works_is_left_alone() {
        let mut c = Conversation::new("a".into(), None, 1.0);
        assert_eq!(Care::of(&c, true).held, "");
        c.busy = true;
        assert_ne!(Care::of(&c, true).held, "");
    }
}
