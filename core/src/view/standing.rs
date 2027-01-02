//! Where a conversation stands for the user: what it asks, how it is drawn, and in which words.

use serde::Serialize;

use crate::conversation::{Conversation, Phase};
use crate::report::Outcome;
use crate::view::activity;

/// What a conversation asks of the user.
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
    /// It answered, and the user has not seen it.
    New,
    /// Nothing to say.
    Calm,
}

/// The drawing of a state. Colours alone would not tell states apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Sign {
    /// It asks something.
    Question,
    /// A plan to approve.
    Plan,
    /// Prepared, to start.
    Start,
    /// Files to decide.
    Decide,
    /// It cannot go on.
    Stuck,
    /// It moves.
    Work,
    /// It is in line.
    Wait,
    /// Nothing left to do.
    Done,
    /// Finished, and still something to decide.
    Flag,
    /// The user stopped it.
    Stopped,
    /// A discussion.
    Talk,
    /// An answer to read.
    Answer,
}

/// Where a conversation stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Standing {
    /// What it asks.
    pub bucket: Bucket,
    /// How it calls.
    pub tone: Tone,
    /// How it is drawn.
    pub sign: Sign,
    /// What the tree says of it.
    pub label: String,
    /// What its own page says, "" for a discussion.
    pub badge: String,
}

impl Standing {
    /// Reads it from a conversation.
    pub fn of(c: &Conversation) -> Self {
        let found = Self::whatever_was_seen(c);
        // What asks something already calls louder.
        if found.tone != Tone::Calm || found.sign == Sign::Stopped || !c.unseen() {
            return found;
        }
        Self {
            tone: Tone::New,
            sign: Sign::Answer,
            label: "New answer".into(),
            ..found
        }
    }

    /// Where it stands, for who has read it all.
    fn whatever_was_seen(c: &Conversation) -> Self {
        if c.busy {
            // It outranks the phase: while it answers after a report or a plan, nothing waits for the user.
            let short = if c.runs() {
                "Running"
            } else if matches!(c.phase, Phase::Chat | Phase::Framing) {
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
                sign: Sign::Work,
                label,
                badge: short.into(),
            };
        }
        if c.prepared.is_some() {
            return Self::new(Bucket::Needs, Tone::Needs, Sign::Start, "Ready to start");
        }
        if !c.questions().is_empty() {
            return Self::new(
                Bucket::Needs,
                Tone::Needs,
                Sign::Question,
                "Needs your answers",
            );
        }
        let undecided = c.undecided();
        match c.phase {
            Phase::Blocked if !c.verdict_hint().is_empty() => Self::new(
                Bucket::Needs,
                Tone::Needs,
                Sign::Decide,
                "Waits for your yes",
            ),
            Phase::Blocked => Self::new(Bucket::Needs, Tone::Needs, Sign::Question, "Needs you"),
            Phase::OffTrack => Self::new(
                Bucket::Needs,
                Tone::Bad,
                Sign::Stuck,
                "Needs you — off track",
            ),
            Phase::Questions => Self::new(
                Bucket::Needs,
                Tone::Needs,
                Sign::Question,
                "Needs your answers",
            ),
            Phase::Ready => Self::new(
                Bucket::Needs,
                Tone::Needs,
                Sign::Plan,
                "Waiting for your go",
            ),
            Phase::Working => Self::new(Bucket::Running, Tone::Running, Sign::Work, "Working"),
            Phase::Queued => Self::new(Bucket::Running, Tone::Running, Sign::Wait, "In line"),
            Phase::Framing => Self::new(Bucket::Running, Tone::Running, Sign::Work, "Preparing"),
            Phase::Done | Phase::Chat if c.failed() => Self::new(
                Bucket::Needs,
                Tone::Bad,
                Sign::Stuck,
                "Needs you — it failed",
            ),
            Phase::Done | Phase::Chat if undecided && was_stopped(c) => {
                Self::new(Bucket::Needs, Tone::Needs, Sign::Decide, "Stopped — decide")
            }
            Phase::Done | Phase::Chat if undecided || c.to_decide() => Self::new(
                Bucket::Needs,
                Tone::Needs,
                Sign::Flag,
                "Finished — decide",
            ),
            Phase::Chat if was_stopped(c) => {
                Self::new(Bucket::Chat, Tone::Calm, Sign::Stopped, "Stopped")
            }
            Phase::Chat if c.frame.is_none() && c.report.is_none() => Self {
                badge: String::new(),
                ..Self::new(Bucket::Chat, Tone::Calm, Sign::Talk, "Discussion")
            },
            Phase::Done | Phase::Chat => {
                Self::new(Bucket::Finished, Tone::Calm, Sign::Done, "Finished")
            }
        }
    }

    /// The same words in the tree and on its page.
    fn new(bucket: Bucket, tone: Tone, sign: Sign, label: &str) -> Self {
        Self {
            bucket,
            tone,
            sign,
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
    use crate::prepared::Prepared;
    use crate::ran::{End, Ran};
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
        c.source = Some("/h/site".into());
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
    fn an_answer_calls_until_it_is_seen() {
        let mut c = Conversation::new("a".into(), None, 1.0);
        c.say(crate::conversation::Role::User, "why?", 2.0);
        assert_eq!(Standing::of(&c).tone, Tone::Calm, "their own words");
        c.say(crate::conversation::Role::Agent, "because", 3.0);
        let found = Standing::of(&c);
        assert_eq!(
            (found.bucket, found.tone, found.sign, found.badge.as_str()),
            (Bucket::Chat, Tone::New, Sign::Answer, "")
        );
        c.busy = true;
        assert_eq!(Standing::of(&c).tone, Tone::Running);
        c.busy = false;
        c.seen_at = 3.0;
        assert_eq!(Standing::of(&c).tone, Tone::Calm);
        c.phase = Phase::Done;
        c.report = Some(Report {
            ended: 4.0,
            ..Report::default()
        });
        assert_eq!(Standing::of(&c).tone, Tone::New, "a work that ended");
        with_file(&mut c);
        assert_eq!(
            Standing::of(&c).tone,
            Tone::Needs,
            "a decision calls louder"
        );
    }

    #[test]
    fn a_failure_calls_the_user_until_something_else_is_said() {
        let label = |more: fn(&mut Conversation)| {
            standing(Phase::Chat, |c| {
                with_file(c);
                c.fail("Engine error: gone", 1.0);
                more(c);
            })
        };
        assert_eq!(
            label(|_| ()),
            (Bucket::Needs, Tone::Bad, "Needs you — it failed".into())
        );
        assert_eq!(
            label(|c| c.say(crate::conversation::Role::Agent, "done", 2.0)).2,
            "Finished — decide"
        );
    }

    #[test]
    fn a_state_has_its_drawing() {
        let sign = |phase, edit: fn(&mut Conversation)| {
            let mut c = Conversation {
                phase,
                ..Conversation::default()
            };
            edit(&mut c);
            Standing::of(&c).sign
        };
        assert_eq!(
            sign(Phase::Chat, |c| c.prepared = Some(Prepared::default())),
            Sign::Start
        );
        assert_eq!(sign(Phase::Ready, |_| ()), Sign::Plan);
        assert_eq!(sign(Phase::Blocked, with_file), Sign::Question);
        assert_eq!(sign(Phase::Done, with_file), Sign::Flag);
        assert_eq!(sign(Phase::Done, |_| ()), Sign::Done);
        assert_eq!(sign(Phase::OffTrack, with_file), Sign::Stuck);
        assert_eq!(sign(Phase::Ready, |c| c.busy = true), Sign::Work);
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
        c.begin_run("ls", Ran::new(String::new(), 0, End::Running), 1.0);
        assert_eq!(Standing::of(&c).badge, "Running");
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
