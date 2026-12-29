//! Where a conversation stands for the user: in which group it goes, and in which words.

use serde::Serialize;

use crate::conversation::{Conversation, Phase};
use crate::report::Outcome;
use crate::view::activity;

/// The groups of the queue, in the order they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Bucket {
    /// Waits for the user.
    Needs,
    /// The agent is on it, or it is in line.
    Running,
    /// Nothing left to do.
    Finished,
    /// A discussion.
    Chat,
}

impl Bucket {
    /// Every group, in order.
    pub const ALL: [Self; 4] = [Self::Needs, Self::Running, Self::Finished, Self::Chat];

    /// Its heading.
    pub fn label(self) -> &'static str {
        match self {
            Self::Needs => "Needs you",
            Self::Running => "Running",
            Self::Finished => "Finished",
            Self::Chat => "Talk",
        }
    }
}

/// How strongly a state calls the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    /// Something is expected of them.
    Needs,
    /// Something went wrong.
    Bad,
    /// It moves by itself.
    Running,
    /// Nothing to say.
    Calm,
}

/// Where a conversation stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Standing {
    /// Its group.
    pub bucket: Bucket,
    /// How it calls.
    pub tone: Tone,
    /// What the queue says of it.
    pub label: String,
    /// What its own page says, "" for a discussion.
    pub badge: String,
}

impl Standing {
    /// Reads it from a conversation.
    pub fn of(c: &Conversation) -> Self {
        if c.busy {
            // It outranks the phase: while it answers after a report or a plan, nothing waits for the user.
            let short = if matches!(c.phase, Phase::Chat | Phase::Framing) {
                "Answering"
            } else {
                "Working"
            };
            let label = if c.activity.is_empty() {
                short.into()
            } else {
                activity::plain(&c.activity)
            };
            return Self {
                bucket: Bucket::Running,
                tone: Tone::Running,
                label,
                badge: short.into(),
            };
        }
        if !c.questions().is_empty() {
            return Self::new(Bucket::Needs, Tone::Needs, "Needs your answers");
        }
        let undecided = !c.pending.is_empty();
        match c.phase {
            Phase::Blocked => Self::new(Bucket::Needs, Tone::Needs, "Needs you"),
            Phase::OffTrack => Self::new(Bucket::Needs, Tone::Bad, "Needs you — off track"),
            Phase::Questions => Self::new(Bucket::Needs, Tone::Needs, "Needs your answers"),
            Phase::Ready => Self::new(Bucket::Needs, Tone::Needs, "Waiting for your go"),
            Phase::Working => Self::new(Bucket::Running, Tone::Running, "Working"),
            Phase::Queued => Self::new(Bucket::Running, Tone::Running, "In line"),
            Phase::Framing => Self::new(Bucket::Running, Tone::Running, "Preparing"),
            Phase::Done | Phase::Chat if undecided && was_stopped(c) => {
                Self::new(Bucket::Needs, Tone::Needs, "Stopped — decide")
            }
            Phase::Done | Phase::Chat if undecided => {
                Self::new(Bucket::Needs, Tone::Needs, "Finished — decide")
            }
            Phase::Chat if was_stopped(c) => Self::new(Bucket::Chat, Tone::Calm, "Stopped"),
            Phase::Chat if c.frame.is_none() && c.report.is_none() => Self {
                badge: String::new(),
                ..Self::new(Bucket::Chat, Tone::Calm, "Discussion")
            },
            Phase::Done | Phase::Chat => Self::new(Bucket::Finished, Tone::Calm, "Finished"),
        }
    }

    /// The same words in the queue and on its page.
    fn new(bucket: Bucket, tone: Tone, label: &str) -> Self {
        Self {
            bucket,
            tone,
            label: label.into(),
            badge: label.into(),
        }
    }
}

/// The user stopped its last work.
fn was_stopped(c: &Conversation) -> bool {
    c.report
        .as_ref()
        .is_some_and(|report| report.outcome == Outcome::Stopped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::{Change, ChangeKind};
    use crate::plan::Question;
    use crate::report::Report;

    fn standing(phase: Phase, edit: impl FnOnce(&mut Conversation)) -> (Bucket, Tone, String) {
        let mut c = Conversation {
            phase,
            ..Conversation::default()
        };
        edit(&mut c);
        let found = Standing::of(&c);
        (found.bucket, found.tone, found.label)
    }

    fn with_file(c: &mut Conversation) {
        c.pending.push(Change::new("a", ChangeKind::Added));
    }

    #[test]
    fn each_phase_has_its_group() {
        for (phase, bucket, tone, label) in [
            (Phase::Chat, Bucket::Chat, Tone::Calm, "Discussion"),
            (Phase::Framing, Bucket::Running, Tone::Running, "Preparing"),
            (
                Phase::Questions,
                Bucket::Needs,
                Tone::Needs,
                "Needs your answers",
            ),
            (
                Phase::Ready,
                Bucket::Needs,
                Tone::Needs,
                "Waiting for your go",
            ),
            (Phase::Queued, Bucket::Running, Tone::Running, "In line"),
            (Phase::Blocked, Bucket::Needs, Tone::Needs, "Needs you"),
            (
                Phase::OffTrack,
                Bucket::Needs,
                Tone::Bad,
                "Needs you — off track",
            ),
            (Phase::Done, Bucket::Finished, Tone::Calm, "Finished"),
        ] {
            assert_eq!(standing(phase, |_| ()), (bucket, tone, label.into()));
        }
    }

    #[test]
    fn an_answer_in_progress_outranks_the_phase() {
        let mut c = Conversation {
            phase: Phase::Done,
            busy: true,
            activity: "read /work/a.md".into(),
            ..Conversation::default()
        };
        let found = Standing::of(&c);
        assert_eq!(
            (found.bucket, found.label.as_str(), found.badge.as_str()),
            (Bucket::Running, "Reading a.md", "Working")
        );
        c.phase = Phase::Chat;
        assert_eq!(Standing::of(&c).badge, "Answering");
    }

    #[test]
    fn files_to_decide_wait_for_the_user() {
        assert_eq!(standing(Phase::Done, with_file).2, "Finished — decide");
        assert_eq!(standing(Phase::Chat, with_file).2, "Finished — decide");
        let asking = |c: &mut Conversation| {
            with_file(c);
            c.asked.push(Question::default());
        };
        assert_eq!(standing(Phase::Chat, asking).2, "Needs your answers");
        let stopped = |c: &mut Conversation| {
            c.report = Some(Report {
                outcome: Outcome::Stopped,
                ..Report::default()
            })
        };
        assert_eq!(
            standing(Phase::Chat, stopped),
            (Bucket::Chat, Tone::Calm, "Stopped".into())
        );
        let both = |c: &mut Conversation| {
            stopped(c);
            with_file(c);
        };
        assert_eq!(
            standing(Phase::Chat, both),
            (Bucket::Needs, Tone::Needs, "Stopped — decide".into())
        );
    }
}
