//! What the user has read of the files that wait: once a change was read, only what is new in it asks to be read.

use serde::{Deserialize, Serialize};

use crate::changes::Change;
use crate::conversation::{Conversation, Role};
use crate::rewind::Mark;
use crate::view::pick::Pick;

/// The last time the user opened a file that waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    /// Names the content they saw.
    pub stamp: u64,
    /// They had read another content of it before.
    pub again: bool,
}

/// Where the user stands with a file they opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Seen {
    /// They read it as it is.
    Read,
    /// It changed since.
    Changed,
}

/// From when on the changes of a file are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Since {
    /// The user's own version: all of them.
    Start,
    /// What the user had read of it before.
    Reading,
    /// Their last request.
    Request,
}

impl Since {
    /// The name it goes by on the wire.
    fn name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Reading => "reading",
            Self::Request => "request",
        }
    }

    /// In words.
    fn label(self) -> &'static str {
        match self {
            Self::Start => "All its changes",
            Self::Reading => "New since you read it",
            Self::Request => "Since your last request",
        }
    }

    /// The one to show: the one asked for, else what is new to the user, among what there is besides `Start`.
    pub fn chosen(asked: Option<Self>, others: &[Self]) -> Self {
        asked
            .or(Some(Self::Reading))
            .filter(|since| others.contains(since))
            .unwrap_or(Self::Start)
    }

    /// What there is to choose from, nothing when there is no choice.
    pub fn picks(on: Self, others: &[Self]) -> Vec<Pick> {
        if others.is_empty() {
            return Vec::new();
        }
        let all = std::iter::once(&Self::Start).chain(others);
        all.map(|since| Pick::new(since.name(), since.label(), *since == on))
            .collect()
    }
}

impl Conversation {
    /// Where the user stands with a file that waits, `None` when they never opened it.
    pub fn seen(&self, change: &Change) -> Option<Seen> {
        let reading = self.readings.get(&change.path)?;
        Some(if reading.stamp == change.stamp {
            Seen::Read
        } else {
            Seen::Changed
        })
    }

    /// The user opens a file, whose content has this stamp now.
    pub fn read(&mut self, path: &str, stamp: u64) -> Reading {
        // The agent may have written it since the files were last looked at.
        if let Some(change) = self.pending.iter_mut().find(|change| change.path == path)
            && change.stamp != stamp
        {
            change.stamp = stamp;
            self.proposal = None;
        }
        let last = self.readings.get(path).copied();
        let reading = last.filter(|last| last.stamp == stamp).unwrap_or(Reading {
            stamp,
            again: last.is_some(),
        });
        self.readings.insert(path.into(), reading);
        reading
    }

    /// How things were at the last request. `None` when it has no mark, or when files were accepted since.
    pub fn last_request(&self) -> Option<&Mark> {
        let mut said = self.messages.iter().rev();
        let request = said.find(|message| message.role == Role::User && !message.midway)?;
        request
            .mark
            .as_ref()
            .filter(|_| self.accepted_at <= request.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::ChangeKind;
    use crate::conversation::Proposal;

    fn change(path: &str, stamp: u64) -> Change {
        Change {
            stamp,
            ..Change::new(path, ChangeKind::Modified)
        }
    }

    #[test]
    fn a_file_that_changes_is_to_be_read_again() {
        let mut c = Conversation::default();
        c.set_pending(vec![change("a", 1), change("b", 1)]);
        assert_eq!(c.seen(&c.pending[0]), None);
        assert!(!c.read("a", 1).again && !c.read("a", 1).again);
        assert_eq!(c.seen(&c.pending[0]), Some(Seen::Read));
        c.set_pending(vec![change("a", 2), change("b", 1)]);
        assert_eq!(c.seen(&c.pending[0]), Some(Seen::Changed));
        assert_eq!(c.seen(&c.pending[1]), None);
        assert!(c.read("a", 2).again, "read before");
        assert!(c.read("a", 2).again, "opened twice, it says the same");
    }

    #[test]
    fn a_file_that_waits_no_more_is_forgotten() {
        let mut c = Conversation::default();
        c.set_pending(vec![change("a", 1)]);
        c.read("a", 1);
        c.set_pending(Vec::new());
        c.set_pending(vec![change("a", 1)]);
        assert_eq!(c.seen(&c.pending[0]), None);
    }

    #[test]
    fn what_was_read_while_it_was_written_drops_the_proposal() {
        let mut c = Conversation::default();
        c.set_pending(vec![change("a", 1)]);
        c.proposal = Some(Proposal::default());
        c.read("a", 1);
        assert!(c.proposal.is_some());
        c.read("a", 2);
        assert!(c.proposal.is_none() && c.seen(&c.pending[0]) == Some(Seen::Read));
    }

    #[test]
    fn what_is_new_is_shown_first() {
        use Since::{Reading, Request, Start};
        assert_eq!(Since::chosen(None, &[Reading, Request]), Reading);
        assert_eq!(Since::chosen(None, &[Request]), Start);
        assert_eq!(Since::chosen(Some(Request), &[Reading, Request]), Request);
        assert_eq!(Since::chosen(Some(Start), &[Reading]), Start);
        assert_eq!(Since::chosen(Some(Request), &[Reading]), Start, "gone");
        assert!(Since::picks(Start, &[]).is_empty());
        let picks = Since::picks(Request, &[Request]);
        let drawn: Vec<_> = picks.iter().map(|p| (p.value.as_str(), p.on)).collect();
        assert_eq!(drawn, [("start", false), ("request", true)]);
    }

    #[test]
    fn the_last_request_counts_until_files_are_accepted() {
        let mut c = Conversation::default();
        assert_eq!(c.last_request(), None);
        c.say(Role::User, "go", 1.0);
        assert_eq!(c.last_request(), None, "it has no mark");
        c.messages[0].mark = Some(Mark::default());
        c.say(Role::User, "on the way", 2.0);
        c.messages[1].midway = true;
        c.say(Role::Agent, "done", 3.0);
        assert!(c.last_request().is_some());
        c.accepted_at = 4.0;
        assert_eq!(c.last_request(), None);
    }
}
