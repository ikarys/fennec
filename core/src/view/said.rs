//! The log, with what can be done with each message.

use std::borrow::Cow;

use serde::Serialize;

use crate::command::{self, Piece};
use crate::conversation::{Conversation, Message, Role};
use crate::handed::{self, Handed};
use crate::host::By;
use crate::ran::{End, Ran};
use crate::text::plural;
use crate::view::failure::Failure;
use crate::view::memory::Keep;
use crate::view::steps::{self, Work};

/// One message.
#[derive(Debug, PartialEq, Serialize)]
pub struct Said<'a> {
    /// Who speaks.
    pub role: Role,
    /// Who answered, `None` for the session's own agent.
    pub by: Option<&'a By>,
    /// What is said, in Markdown for the agent.
    pub text: Cow<'a, str>,
    /// What a program said of what went wrong, "" when the text holds it all.
    pub detail: String,
    /// The files the user handed with it.
    pub files: Vec<Handed>,
    /// How it starts when it calls a command, like `/fix`. "" when it does not.
    pub command: &'a str,
    /// What the model got in its place. Empty when it got the same.
    pub prompt: &'a [Piece],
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
    /// It says that all above was summed up for the model.
    pub summed: bool,
    /// What to know of it, "" for nothing.
    pub note: &'static str,
    /// What the agent proposes to keep for the next sessions.
    pub keeps: Vec<Keep<'a>>,
    /// What can be done with it.
    pub offers: Vec<Offer>,
    /// What came of it, when it is a command the user ran: the text is the command.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ran: Option<Run<'a>>,
}

/// A command the user ran on their machine.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Run<'a> {
    /// What it printed, the end of it when it is long.
    pub output: &'a str,
    /// Where it ran, and what was not there.
    pub place: String,
    /// How it ended, "" while it runs.
    pub end: String,
    /// It went wrong.
    pub failed: bool,
    /// It is in the terminal: that is where to look.
    pub terminal: bool,
}

impl<'a> Run<'a> {
    /// Reads it.
    fn of(ran: &'a Ran) -> Self {
        let place = match ran.place.as_str() {
            "" => "On your machine, in your home".into(),
            place => format!("On your machine, in {place}"),
        };
        let place = match ran.waited {
            0 => place,
            files => format!(
                "{place}, without the {} that {}",
                plural(files, "file"),
                if files == 1 { "waits" } else { "wait" }
            ),
        };
        let cut = if ran.cut {
            ", only its end is kept"
        } else {
            ""
        };
        Self {
            output: &ran.output,
            place,
            end: ran.ending() + cut,
            failed: matches!(ran.end, End::Code(..=-1 | 1..) | End::Stopped),
            terminal: ran.end == End::Terminal,
        }
    }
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
    /// Make a command of it, to ask it elsewhere.
    Keep,
    /// Go on another way in a new session.
    Fork,
    /// Ask something else in its place.
    Edit,
    /// Ask the same again.
    Replay,
    /// Write the plan again.
    Plan,
    /// Ask before files go in the folder, from now on.
    AskFirst,
    /// Look at the files that went there.
    See,
    /// Have the files that were dropped back.
    Restore,
}

/// The whole log.
pub fn all(c: &Conversation) -> Vec<Said<'_>> {
    let said = |(at, message): (usize, &'_ Message)| Offer::of(c, at, message);
    let messages = c.messages.iter();
    let offers = messages.clone().enumerate().map(said);
    messages
        .zip(offers)
        .map(|(message, offers)| {
            let (text, files) = match message.role {
                Role::User => handed::split(&message.text),
                _ => (message.text.as_str(), Vec::new()),
            };
            let (text, detail) = if message.failed {
                let Failure { said, detail } = Failure::read(text);
                (Cow::Owned(said), detail)
            } else {
                (Cow::Borrowed(text), String::new())
            };
            let (time, speed) = steps::took(message.took.as_ref());
            Said {
                role: message.role,
                by: message.by.as_ref(),
                text,
                detail,
                files,
                command: call(message),
                prompt: &message.prompt,
                work: Work::of(&message.steps),
                time,
                speed,
                at: message.at,
                failed: message.failed,
                summed: message.summed,
                note: if message.midway {
                    "read while it worked"
                } else {
                    ""
                },
                keeps: message.keeps.iter().map(Keep::of).collect(),
                offers,
                ran: message.ran.as_ref().map(Run::of),
            }
        })
        .collect()
}

/// The command a message starts with, "" when it calls none.
fn call(message: &Message) -> &str {
    let name = command::called(&message.text).filter(|_| !message.prompt.is_empty());
    name.map_or("", |name| &message.text[..=name.len()])
}

impl Offer {
    /// It says that the plan could not be written, once or many times, and nothing came since. A request that led to a plan
    /// has no mark to go back to: the plan itself is asked again.
    fn replans(c: &Conversation, at: usize) -> bool {
        let asked = c.messages[..at].iter().rfind(|message| !message.failed);
        c.messages[at].failed
            && at + 1 == c.messages.len()
            && asked.is_some_and(|message| message.role == Role::User)
            && c.request_of(at).is_none()
            && !c.is_work()
            && c.at_rest().is_ok()
    }

    /// What can be done with the message at this place.
    fn of(c: &Conversation, at: usize, message: &Message) -> Vec<Self> {
        let role = message.role;
        let free = |kind| Self {
            kind,
            warning: String::new(),
        };
        let alone = message.unasked && c.auto_file;
        let asks = alone && !c.messages[at + 1..].iter().any(|later| later.unasked);
        let filed = c.filed.iter().any(|filed| filed.at == message.at);
        if filed || asks {
            let see = filed.then(|| free(Kind::See));
            let asks = asks.then(|| free(Kind::AskFirst));
            return see.into_iter().chain(asks).collect();
        }
        if message.dropped.is_some() && at + 1 == c.messages.len() && c.dropped().is_some() {
            return vec![free(Kind::Restore)];
        }
        // What failed is only asked again when it was the answer.
        let unanswered = message.failed && at > 0 && c.messages[at - 1].role == Role::User;
        if Self::replans(c, at) {
            return vec![free(Kind::Plan)];
        }
        // Neither has what only led to a plan.
        if role == Role::System && !unanswered || message.text.is_empty() {
            return Vec::new();
        }
        let mut offers = if unanswered {
            Vec::new()
        } else {
            vec![free(Kind::Copy)]
        };
        if role == Role::User && !message.midway && !c.is_work() && message.prompt.is_empty() {
            offers.push(free(Kind::Keep));
        }
        // A work of the factory belongs to its team, nothing moves under an agent that works, and what was read on the
        // way is no request.
        if message.midway || c.is_work() || c.at_rest().is_err() {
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
    use crate::filed::Filed;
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
        let request = vec![Kind::Copy, Kind::Keep, Kind::Fork, Kind::Edit, Kind::Replay];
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
    fn a_plan_that_could_not_be_written_is_asked_again_however_many_times() {
        let mut c = talked();
        c.say(Role::User, "a loyalty card", 5.0);
        c.fail("Could not prepare a frame: no", 6.0);
        assert_eq!(kinds(&c)[6], [Kind::Plan]);
        c.fail("Could not prepare a frame: no", 7.0);
        let found = kinds(&c);
        assert_eq!((&found[6], &found[7]), (&vec![], &vec![Kind::Plan]));
    }

    #[test]
    fn the_last_files_that_went_alone_offer_to_ask_again() {
        let mut c = talked();
        c.say(Role::System, "2 files put in ~/a", 5.0);
        c.messages[4].unasked = true;
        c.messages[5].unasked = true;
        assert!(kinds(&c)[5].is_empty(), "the user took it back already");
        c.auto_file = true;
        assert_eq!(kinds(&c)[4..], [vec![], vec![Kind::AskFirst]]);
        for at in [4.0, 5.0] {
            c.file(Filed {
                at,
                ..Filed::default()
            });
        }
        let found = kinds(&c);
        assert_eq!(
            (&found[4], &found[5]),
            (&vec![Kind::See], &vec![Kind::See, Kind::AskFirst])
        );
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
    fn the_files_of_a_request_are_shown_apart_from_its_words() {
        let mut c = talked();
        for at in [0, 1] {
            c.messages[at].text = "Look\n\n.fennec/a.png".into();
        }
        let shown = all(&c);
        assert_eq!(
            (&*shown[0].text, shown[0].files[0].name.as_str()),
            ("Look", "a.png")
        );
        assert!(shown[1].files.is_empty() && shown[1].text.ends_with(".png"));
    }

    #[test]
    fn a_message_that_calls_a_command_says_which_and_what_the_model_got() {
        let mut c = talked();
        c.messages[0].text = "/fix the total".into();
        assert_eq!(all(&c)[0].command, "", "a path starts the same way");
        let text = "Fix it.".into();
        c.messages[0].prompt = vec![Piece { text, typed: false }];
        let said = &all(&c)[0];
        assert_eq!((said.command, said.prompt.len()), ("/fix", 1));
        assert!(!kinds(&c)[0].contains(&Kind::Keep), "it is one already");
        // Several messages read at once: the command is not at the start.
        c.messages[0].text = "in blue\n\n/fix".into();
        assert_eq!(all(&c)[0].command, "");
    }

    #[test]
    fn nothing_is_asked_again_when_one_cannot_go_back() {
        let stays = |kind: &Kind| matches!(kind, Kind::Copy | Kind::Keep);
        let only_copy = |c: &Conversation| kinds(c).iter().flatten().all(stays);
        let mut old = talked();
        old.messages
            .iter_mut()
            .for_each(|message| message.mark = None);
        let (mut busy, mut work) = (talked(), talked());
        busy.busy = true;
        work.job = Some(Job::default());
        assert!(only_copy(&old) && only_copy(&busy) && only_copy(&work));
        assert!(
            kinds(&work)
                .iter()
                .flatten()
                .all(|kind| *kind == Kind::Copy)
        );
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
