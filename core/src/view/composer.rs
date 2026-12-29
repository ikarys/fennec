//! The line one writes in: where the words go, and what can be done from there.

use serde::Serialize;

use crate::conversation::{Conversation, Phase};
use crate::plan::TaskStatus;

/// The state of the line for one conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Composer {
    /// What sending does: "Say", "Note", "Answer"…
    pub target: &'static str,
    /// What to write.
    pub placeholder: &'static str,
    /// What they will probably say next, one key away. "" when nothing is worth offering.
    pub next: String,
    /// What happens if the user leaves now, "" when it depends on them.
    pub leave: &'static str,
    /// A message can be sent now.
    pub can_send: bool,
    /// Something can be stopped.
    pub can_stop: bool,
    /// The work can be handed over.
    pub can_hand_over: bool,
}

impl Composer {
    /// Reads it from a conversation.
    pub fn of(c: &Conversation) -> Self {
        let more = c
            .frame
            .as_ref()
            .is_some_and(|frame| frame.count(TaskStatus::Todo) > 0);
        let (target, placeholder) = match c.phase {
            Phase::Working | Phase::Queued if more => ("Note", "Leave a note for the next task"),
            Phase::Working | Phase::Queued => ("Note", "Leave a note"),
            Phase::Blocked => ("Answer", "Answer, and it goes on"),
            Phase::OffTrack => ("Fix", "Tell it what to change, and it goes on"),
            Phase::Ready | Phase::Questions => ("Correct", "Correct something, or just talk"),
            Phase::Chat | Phase::Framing | Phase::Done => ("Say", "Say what you want"),
        };
        let placeholder = match c.verdict_hint() {
            "" => placeholder,
            hint => hint,
        };
        let leave = match (c.phase.under_way(), c.notes.is_empty(), more) {
            (false, ..) => "",
            (_, true, _) => "You can leave, this page will call you.",
            (_, _, true) => "Noted. It will read it when it starts the next task.",
            _ => "Noted. It will do it before it finishes.",
        };
        let talks = matches!(c.phase, Phase::Chat | Phase::Done) && c.questions().is_empty();
        let runs = c.busy || c.phase.under_way();
        Self {
            target,
            placeholder,
            next: if talks && !runs {
                c.next.clone()
            } else {
                String::new()
            },
            leave,
            can_send: c.phase.under_way() || !(c.busy || c.phase == Phase::Framing),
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

    fn composer(phase: Phase, edit: impl FnOnce(&mut Conversation)) -> Composer {
        let mut c = Conversation {
            phase,
            ..Conversation::default()
        };
        edit(&mut c);
        Composer::of(&c)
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
                .ends_with("the next task.")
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
        assert_eq!(
            (idle.can_send, idle.can_stop, idle.can_hand_over),
            (true, false, true)
        );
        assert!(!composer(Phase::Chat, |_| ()).can_hand_over);
        let busy = composer(Phase::Chat, |c| {
            said(c);
            c.busy = true
        });
        assert_eq!(
            (busy.can_send, busy.can_stop, busy.can_hand_over),
            (false, true, false)
        );
        let working = composer(Phase::Working, |c| c.busy = true);
        assert_eq!((working.can_send, working.can_stop), (true, true));
    }
}
