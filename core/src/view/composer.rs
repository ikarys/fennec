//! The line one writes in: where the words go, and what can be done from there.

use serde::Serialize;

use crate::conversation::{Conversation, Phase};
use crate::handed::{self, Handed};
use crate::plan::TaskStatus;
use crate::waiting::Waiting;

/// The state of the line for one conversation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Composer<'a> {
    /// What sending does: "Say", "Note", "Answer"…
    pub target: &'static str,
    /// What to write.
    pub placeholder: &'static str,
    /// What they will probably say next, one key away. "" when nothing is worth offering.
    pub next: String,
    /// The files that go with it.
    pub next_files: Vec<Handed>,
    /// What happens if the user leaves now, "" when it depends on them.
    pub leave: &'static str,
    /// What was said while it works, and not read yet.
    pub waiting: Vec<Wait<'a>>,
    /// Something can be stopped.
    pub can_stop: bool,
    /// The work can be handed over.
    pub can_hand_over: bool,
}

/// A message that waits.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Wait<'a> {
    /// What it says.
    pub text: &'a str,
    /// The files handed with it.
    pub files: Vec<Handed>,
    /// When it was said, in Unix seconds. It names it in what the page asks.
    pub at: f64,
    /// When it will be read.
    pub when: &'static str,
}

impl<'a> Composer<'a> {
    /// Reads it from a conversation.
    pub fn of(c: &'a Conversation) -> Self {
        let more = c
            .frame
            .as_ref()
            .is_some_and(|frame| frame.count(TaskStatus::Todo) > 0);
        let runs = c.busy || c.phase.under_way() || c.phase == Phase::Framing;
        let when = if c.phase == Phase::Framing {
            "read once the plan is written"
        } else {
            "read after this step"
        };
        let (target, placeholder) = match c.phase {
            Phase::Framing => (
                "Say it now, read once the plan is written",
                "Add or correct something while it works",
            ),
            Phase::Chat | Phase::Done | Phase::Ready | Phase::Questions if c.busy => (
                "Say it now, read after this step",
                "Add or correct something while it works",
            ),
            Phase::Working => ("Note", "Add or correct something while it works"),
            Phase::Queued => ("Note", "Leave a note, read when it starts"),
            Phase::Blocked => ("Answer", "Answer, and it goes on"),
            Phase::OffTrack => ("Fix", "Tell it what to change, and it goes on"),
            Phase::Ready | Phase::Questions => ("Correct", "Correct something, or just talk"),
            Phase::Chat | Phase::Done => ("Say", "Say what you want"),
        };
        let placeholder = match c.verdict_hint() {
            "" => placeholder,
            hint => hint,
        };
        let leave = match (c.phase, c.unread_notes().is_empty()) {
            (Phase::Queued | Phase::Working, true) => "You can leave, this page will call you.",
            (Phase::Queued, _) => "Noted. It will read it when it starts.",
            // Its last words or a check may run: then there is no step left to read it after.
            (Phase::Working, _) if more => {
                "Noted. It will read it after this step, or with the next task."
            }
            (Phase::Working, _) => {
                "Noted. It will read it after this step, or do it before it finishes."
            }
            _ => "",
        };
        let talks = matches!(c.phase, Phase::Chat | Phase::Done) && c.questions().is_empty();
        let unread = c.unread();
        let offered = if unread.is_empty() && talks && !runs {
            &c.next
        } else {
            &unread
        };
        let (next, next_files) = handed::split(offered);
        let waiting = c.waiting.iter().filter(|_| runs);
        Self {
            target,
            placeholder,
            next: next.into(),
            next_files,
            leave,
            waiting: waiting
                .map(|Waiting { text, at, .. }| {
                    let (text, files) = handed::split(text);
                    Wait {
                        text,
                        files,
                        at: *at,
                        when,
                    }
                })
                .collect(),
            can_stop: runs,
            // A work of the factory is handed over already.
            can_hand_over: !runs
                && c.job.is_none()
                && matches!(c.phase, Phase::Chat | Phase::Done)
                && !c.messages.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::Role;
    use crate::plan::{Frame, Task};

    /// The line of a conversation that lives as long as the test.
    fn composer(phase: Phase, edit: impl FnOnce(&mut Conversation)) -> Composer<'static> {
        let c = Box::leak(Box::new(Conversation {
            phase,
            ..Conversation::default()
        }));
        edit(c);
        Composer::of(c)
    }

    #[test]
    fn the_line_says_where_the_words_go() {
        for (phase, target) in [
            (Phase::Chat, "Say"),
            (Phase::Working, "Note"),
            (Phase::Blocked, "Answer"),
            (Phase::OffTrack, "Fix"),
            (Phase::Ready, "Correct"),
        ] {
            assert_eq!(composer(phase, |_| ()).target, target);
        }
    }

    #[test]
    fn a_note_is_confirmed_until_it_is_read() {
        assert!(
            composer(Phase::Working, |_| ())
                .leave
                .starts_with("You can leave")
        );
        let noted = |c: &mut Conversation| c.notes.push("x".into());
        assert!(
            composer(Phase::Working, noted)
                .leave
                .ends_with("before it finishes.")
        );
        let planned = |c: &mut Conversation| {
            noted(c);
            c.frame = Some(Frame {
                tasks: vec![Task::default()],
                ..Frame::default()
            });
        };
        assert!(
            composer(Phase::Queued, planned)
                .leave
                .ends_with("when it starts.")
        );
        let going = |c: &mut Conversation| planned(c);
        assert!(
            composer(Phase::Working, going)
                .leave
                .ends_with("the next task.")
        );
        let read = |c: &mut Conversation| {
            noted(c);
            c.read_notes();
        };
        assert!(
            composer(Phase::Working, read)
                .leave
                .starts_with("You can leave")
        );
        assert_eq!(composer(Phase::Done, noted).leave, "");
    }

    #[test]
    fn a_next_step_is_offered_when_the_user_is_free_to_talk() {
        let next = |phase, edit: fn(&mut Conversation)| {
            composer(phase, |c| {
                c.next = "test it".into();
                edit(c);
            })
            .next
        };
        assert_eq!(next(Phase::Chat, |_| ()), "test it");
        assert_eq!(next(Phase::Done, |_| ()), "test it");
        assert_eq!(next(Phase::Chat, |c| c.busy = true), "");
        assert_eq!(next(Phase::Chat, |c| c.asked = vec![<_>::default()]), "");
        for phase in [Phase::Ready, Phase::Blocked, Phase::Working] {
            assert_eq!(next(phase, |_| ()), "");
        }
        let said = |c: &mut Conversation| assert!(c.hear("no, stop here", 1.0).is_ok());
        assert_eq!(next(Phase::Chat, said), "");
    }

    #[test]
    fn only_what_works_now_is_offered() {
        let said = |c: &mut Conversation| c.say(Role::User, "x", 1.0);
        let idle = composer(Phase::Chat, said);
        assert_eq!((idle.can_stop, idle.can_hand_over), (false, true));
        assert!(!composer(Phase::Chat, |_| ()).can_hand_over);
        let busy = composer(Phase::Chat, |c| {
            said(c);
            c.busy = true
        });
        assert_eq!((busy.can_stop, busy.can_hand_over), (true, false));
        let working = composer(Phase::Working, |c| c.busy = true);
        assert!(working.can_stop);
    }

    #[test]
    fn what_waits_says_when_it_is_read_and_goes_back_to_the_line_once_all_stops() {
        let more = |c: &mut Conversation| {
            c.waiting = vec![Waiting {
                prompt: Vec::new(),
                text: "in blue".into(),
                at: 2.0,
            }];
        };
        let answers = |c: &mut Conversation| {
            more(c);
            c.busy = true;
        };
        for phase in [Phase::Chat, Phase::Ready, Phase::Done] {
            let line = composer(phase, answers);
            let wait = &line.waiting[0];
            assert_eq!((wait.text, wait.when), ("in blue", "read after this step"));
            assert!(line.target.ends_with(wait.when) && line.next.is_empty());
        }
        let framing = composer(Phase::Framing, answers);
        assert_eq!(framing.waiting[0].when, "read once the plan is written");
        for phase in [Phase::Chat, Phase::Ready, Phase::Questions] {
            let line = composer(phase, more);
            assert_eq!((line.next.as_str(), line.waiting.len()), ("in blue", 0));
        }
    }
}
