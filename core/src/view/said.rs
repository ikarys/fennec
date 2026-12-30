//! The log, with what can be done with each message.

use serde::Serialize;

use crate::conversation::{Conversation, Message, Role};
use crate::text::plural;
use crate::view::steps::{self, Work};

/// One message.
#[derive(Debug, PartialEq, Serialize)]
pub struct Said<'a> {
    /// Who speaks.
    pub role: Role,
    /// What is said, in Markdown for the agent.
    pub text: &'a str,
    /// What the agent did before it answered.
    pub work: Option<Work>,
    /// How long the answer took, "" when it is not known.
    pub time: String,
    /// How fast the model wrote, on average, "" when it is not known.
    pub speed: String,
    /// When, in Unix seconds. It names the message in what the page asks.
    pub at: f64,
    /// It says what went wrong.
    pub failed: bool,
    /// What to know of it, "" for nothing.
    pub note: &'static str,
    /// What can be done with it.
    pub offers: Vec<Offer>,
}

/// Something to do with a message.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Offer {
    /// What it is.
    pub kind: Kind,
    /// What it costs, to read before. "" when nothing is lost.
    pub warning: String,
}

/// What can be done with a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Take its text.
    Copy,
    /// Go on another way in a new session.
    Fork,
    /// Ask something else in its place.
    Edit,
    /// Ask the same again.
    Replay,
}

/// The whole log.
pub fn all(c: &Conversation) -> Vec<Said<'_>> {
    let said = |(at, message): (usize, &'_ Message)| Offer::of(c, at, message);
    let messages = c.messages.iter();
    let offers = messages.clone().enumerate().map(said);
    messages
        .zip(offers)
        .map(|(message, offers)| {
            let (time, speed) = steps::took(message.took.as_ref());
            Said {
                role: message.role,
                text: &message.text,
                work: Work::of(&message.steps),
                time,
                speed,
                at: message.at,
                failed: message.failed,
                note: if message.midway {
                    "read while it worked"
                } else {
                    ""
                },
                offers,
            }
        })
        .collect()
}

impl Offer {
    /// What can be done with the message at this place.
    fn of(c: &Conversation, at: usize, message: &Message) -> Vec<Self> {
        let role = message.role;
        // What failed is only asked again when it was the answer.
        let unanswered = message.failed && at > 0 && c.messages[at - 1].role == Role::User;
        // Neither has what only led to a plan.
        if role == Role::System && !unanswered || message.text.is_empty() {
            return Vec::new();
        }
        let free = |kind| Self {
            kind,
            warning: String::new(),
        };
        let mut offers = if unanswered {
            Vec::new()
        } else {
            vec![free(Kind::Copy)]
        };
        // A work of the factory belongs to its team, nothing moves under an agent that works, and what was read on the
        // way is no request.
        if message.midway || c.job.is_some() || c.at_rest().is_err() {
            return offers;
        }
        if c.messages[at].mark.is_some() {
            offers.push(free(Kind::Fork));
        }
        if let Some(request) = c.request_of(at) {
            // An answer is asked again from its request, right above: twice the same button would say nothing more.
            let kinds: &[Kind] = match role {
                Role::User => &[Kind::Edit, Kind::Replay],
                _ if unanswered => &[Kind::Replay],
                _ => &[],
            };
            offers.extend(kinds.iter().map(|&kind| Self {
                kind,
                warning: warning(c, request),
            }));
        }
        offers
    }
}

/// What is lost when a request is asked again. Its own answer is what one wants to replace: nothing to say of it.
fn warning(c: &Conversation, request: usize) -> String {
    let below = c.messages[request + 1..].iter();
    let requests = below.filter(|message| message.role == Role::User).count();
    let dropped = match requests {
        0 => return String::new(),
        1 => "request".to_owned(),
        _ => plural(requests, "request"),
    };
    let kept = if c.accepted_at > c.messages[request].at {
        " The files you accepted since stay in your folder."
    } else {
        ""
    };
    format!(
        "This drops the {dropped} below, the answers, and what they changed in the agent's files.{kept}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::factory::job::Job;
    use crate::rewind::Mark;

    /// Two requests with their answers, then a word of Fennec.
    fn talked() -> Conversation {
        let mut c = Conversation::default();
        let roles = [
            Role::User,
            Role::Agent,
            Role::User,
            Role::Agent,
            Role::System,
        ];
        for (at, role) in roles.into_iter().enumerate() {
            c.say(role, "text", at as f64);
            c.messages[at].mark = (role != Role::System).then(Mark::default);
        }
        c
    }

    fn kinds(c: &Conversation) -> Vec<Vec<Kind>> {
        let kinds = |said: Said<'_>| said.offers.iter().map(|offer| offer.kind).collect();
        all(c).into_iter().map(kinds).collect()
    }

    #[test]
    fn a_request_can_be_changed_or_asked_again_and_not_its_answer() {
        let request = vec![Kind::Copy, Kind::Fork, Kind::Edit, Kind::Replay];
        let answer = vec![Kind::Copy, Kind::Fork];
        assert_eq!(
            kinds(&talked()),
            [request.clone(), answer.clone(), request, answer, vec![]]
        );
    }

    #[test]
    fn what_was_left_without_an_answer_is_asked_again() {
        let mut c = talked();
        c.fail("Not committed", 5.0);
        c.say(Role::User, "more", 6.0);
        c.messages[6].mark = Some(Mark::default());
        c.fail("Engine error: gone", 7.0);
        let found = kinds(&c);
        assert_eq!((&found[5], &found[7]), (&vec![], &vec![Kind::Replay]));
        assert_eq!(c.request_of(c.marked(7.0).unwrap()), Some(6));
        assert!(all(&c)[7].failed && !all(&c)[6].failed);
    }

    #[test]
    fn what_was_read_on_the_way_says_so_and_is_only_copied() {
        let mut c = talked();
        c.messages[2].midway = true;
        assert_eq!(kinds(&c)[2], [Kind::Copy]);
        let notes: Vec<_> = all(&c).iter().map(|said| said.note).collect();
        assert_eq!(notes[1..3], ["", "read while it worked"]);
    }

    #[test]
    fn only_a_copy_is_offered_when_one_cannot_go_back() {
        let only_copy = |c: &Conversation| kinds(c)[..4].iter().all(|kinds| *kinds == [Kind::Copy]);
        let mut old = talked();
        old.messages
            .iter_mut()
            .for_each(|message| message.mark = None);
        let (mut busy, mut work) = (talked(), talked());
        busy.busy = true;
        work.job = Some(Job::default());
        assert!(only_copy(&old) && only_copy(&busy) && only_copy(&work));
    }

    #[test]
    fn what_would_be_lost_is_said() {
        let mut c = talked();
        let warning =
            |c: &Conversation, at: usize| all(c)[at].offers.last().unwrap().warning.clone();
        assert_eq!(
            warning(&c, 2),
            "",
            "its answer is what one wants to replace"
        );
        assert!(warning(&c, 0).contains("the request below") && !warning(&c, 0).contains("folder"));
        c.accepted_at = 1.5;
        assert!(warning(&c, 0).contains("stay in your folder"));
    }
}
