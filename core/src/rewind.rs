//! Going back in a conversation: what is below a message is dropped, the session and the files are as they were there.

use serde::{Deserialize, Serialize};

use crate::conversation::{Conversation, Message, Phase, Refused, Role};
use crate::spent::Counted;

/// The files the agent had changed at one moment, and where they are kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// Name of what holds the files it had written, "" when there were none.
    pub name: String,
    /// The ones it had removed.
    pub gone: Vec<String>,
}

/// How things were at a message: just before a request, just after an answer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    /// The agent's files.
    pub files: Kept,
    /// The engine's session.
    pub session: Option<String>,
    /// How long that session was, in bytes.
    pub length: u64,
}

impl Conversation {
    /// The message said at this time that one can go back to. A failure leads to the request it left without an answer.
    pub fn marked(&self, said_at: f64) -> Result<usize, Refused> {
        self.at_rest()?;
        let same = |message: &Message| message.at.total_cmp(&said_at).is_eq();
        self.messages
            .iter()
            .position(|message| same(message) && (message.mark.is_some() || message.failed))
            .ok_or(Refused("one cannot go back to this message"))
    }

    /// The files the user dropped last, while nothing was said since: later they would hide what came in meanwhile.
    pub fn dropped(&self) -> Option<&Kept> {
        let last = self.messages.last()?;
        let free = !self.is_work() && self.at_rest().is_ok() && self.pending.is_empty();
        last.dropped.as_ref().filter(|_| free)
    }

    /// These files wait again: what said that they were gone goes.
    pub fn restored(&mut self) {
        self.messages.pop();
    }

    /// The request to ask again to replay a message: itself, or the one it answers, not what was read on the way.
    pub fn request_of(&self, at: usize) -> Option<usize> {
        let request = self.messages[..=at]
            .iter()
            .rposition(|message| message.role == Role::User && !message.midway)?;
        self.messages[request].mark.as_ref().map(|_| request)
    }

    /// Drops all that came after an answer, or a request and all that came after it. Gives how the files were.
    ///
    /// A plan or a result does not survive: what was said of it may be gone.
    pub fn go_back(&mut self, at: usize) -> Option<Mark> {
        let message = self.messages.get(at)?;
        let (mark, is_request) = (message.mark.clone()?, message.role == Role::User);
        self.messages.truncate(at + usize::from(!is_request));
        self.phase = Phase::Chat;
        (self.frame, self.report, self.last_item) = (None, None, None);
        (self.asked, self.notes, self.waiting) = (Vec::new(), Vec::new(), Vec::new());
        self.next.clear();
        // The team that did the plan leaves with it.
        self.job = None;
        self.flow.clear();
        self.did.clear();
        self.proposal = None;
        self.additions = 0;
        self.session.clone_from(&mark.session);
        self.session_length = Some(mark.length);
        Some(mark)
    }

    /// The same conversation up to a message, to go on another way beside it. A request waits to be sent, or changed.
    pub fn fork(&self, at: usize) -> Option<(Self, Mark)> {
        let mut fork = self.clone();
        let mark = fork.go_back(at)?;
        if let Some(request) = self.messages.get(at).filter(|m| m.role == Role::User) {
            fork.next.clone_from(&request.text);
        }
        // In front: the list of sessions cuts long titles.
        fork.title = format!("Fork: {}", self.title);
        (fork.usage, fork.auto_commit, fork.auto_file) = (None, false, false);
        // What was said before it is in the total of the project already.
        fork.counted = Some(Counted {
            until: fork.said_until(),
            ..Counted::default()
        });
        fork.allowed.clear();
        fork.programs.clear();
        fork.all = false;
        fork.fenced = false;
        // Its files are another copy, which nobody read, and nothing went in the folder from there.
        fork.readings.clear();
        fork.filed.clear();
        Some((fork, mark))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Frame;

    /// Two requests with their answers, and what Fennec said in between.
    fn talked() -> Conversation {
        let mut c = Conversation::new("c".into(), None, 0.0);
        let turns = [
            (Role::User, "one", 0),
            (Role::Agent, "1", 10),
            (Role::System, "Accepted", 0),
            (Role::User, "two", 10),
            (Role::Agent, "2", 20),
        ];
        for (at, (role, text, length)) in turns.into_iter().enumerate() {
            c.say(role, text, at as f64);
            c.messages[at].mark = (role != Role::System).then(|| Mark {
                session: Some("s".into()),
                length,
                ..Mark::default()
            });
        }
        c.title = "Talk".into();
        c.frame = Some(Frame::default());
        c.phase = Phase::Ready;
        c
    }

    fn texts(c: &Conversation) -> Vec<&str> {
        c.messages.iter().map(|m| m.text.as_str()).collect()
    }

    #[test]
    fn a_request_goes_with_what_is_below_an_answer_stays() {
        let mut c = talked();
        assert_eq!(c.go_back(4).unwrap().length, 20);
        assert_eq!(texts(&c).len(), 5);
        c.go_back(3).unwrap();
        assert_eq!(texts(&c), ["one", "1", "Accepted"]);
        assert_eq!(
            (c.session.as_deref(), c.session_length),
            (Some("s"), Some(10))
        );
        assert!(c.phase == Phase::Chat && c.frame.is_none());
        assert_eq!(c.go_back(2), None, "it has no mark");
        assert_eq!(c.go_back(9), None);
    }

    #[test]
    fn an_answer_is_replayed_from_its_request() {
        let mut c = talked();
        assert_eq!(
            [0, 1, 3, 4].map(|at| c.request_of(at)),
            [0, 0, 3, 3].map(Some)
        );
        c.messages[3].mark = None;
        assert_eq!(c.request_of(4), None);
        c.messages[3].midway = true;
        assert_eq!(c.request_of(4), Some(0), "it was read on the way");
    }

    #[test]
    fn a_message_is_found_by_its_time_when_nothing_runs() {
        let mut c = talked();
        assert_eq!(c.marked(3.0), Ok(3));
        assert!(c.marked(2.0).is_err() && c.marked(7.0).is_err());
        c.busy = true;
        assert!(c.marked(3.0).is_err());
    }

    #[test]
    fn a_fork_from_a_request_offers_it_again() {
        let c = talked();
        let (fork, _) = c.fork(3).unwrap();
        assert_eq!(fork.spent_since(0).0.user, 0, "counted where it was said");
        assert_eq!(texts(&fork), ["one", "1", "Accepted"]);
        assert_eq!(
            (fork.next.as_str(), fork.title.as_str()),
            ("two", "Fork: Talk")
        );
        let (fork, _) = c.fork(1).unwrap();
        assert_eq!((texts(&fork), fork.next.as_str()), (vec!["one", "1"], ""));
        assert_eq!(texts(&c).len(), 5, "the first one does not change");
    }
}
