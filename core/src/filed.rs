//! What went in the folder of the user: kept to be looked at again, and taken back.

use serde::{Deserialize, Serialize};

use crate::changes::Change;
use crate::conversation::Conversation;

/// How many are kept: a long session must stay quick to open.
const KEPT: usize = 30;

/// Files the user accepted together.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filed {
    /// Names it, and the folders where its changes and what it replaced are kept.
    pub id: String,
    /// When: the message that says it has the same time.
    pub at: f64,
    /// The files, each with the stamp it had once in the folder.
    pub changes: Vec<Change>,
    /// The commit made of them, `None` when they were only put there.
    pub commit: Option<Committed>,
    /// The user took it back.
    pub undone: bool,
}

/// A commit of accepted files.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Committed {
    /// Its short name.
    pub name: String,
    /// The branch it is on.
    pub branch: String,
    /// The whole message.
    pub message: String,
    /// The command that sends it away, "" when the repository has nowhere to send it.
    pub push: String,
}

impl Conversation {
    /// Keeps what just went in the folder, and drops the oldest.
    pub fn file(&mut self, filed: Filed) {
        self.filed.push(filed);
        let over = self.filed.len().saturating_sub(KEPT);
        self.filed.drain(..over);
    }

    /// The only one that can be taken back now: the last, as the others hold what it was made on.
    pub fn last_filed(&self) -> Option<&Filed> {
        let free = !self.is_work() && self.at_rest().is_ok();
        self.filed
            .iter()
            .rfind(|filed| !filed.undone)
            .filter(|_| free)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filed(id: usize) -> Filed {
        Filed {
            id: id.to_string(),
            ..Filed::default()
        }
    }

    #[test]
    fn only_the_last_one_that_holds_can_be_taken_back() {
        let mut c = Conversation::default();
        assert_eq!(c.last_filed(), None);
        (0..KEPT + 2).for_each(|id| c.file(filed(id)));
        assert_eq!((c.filed.len(), c.filed[0].id.as_str()), (KEPT, "2"));
        c.filed[KEPT - 1].undone = true;
        assert_eq!(c.last_filed(), Some(&filed(KEPT)));
        c.busy = true;
        assert_eq!(c.last_filed(), None);
    }
}
