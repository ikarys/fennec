//! One conversation as its page shows it.

use serde::Serialize;

use crate::conversation::{Conversation, Message, Phase, Role, Usage};
use crate::plan::{CheckBefore, Frame, Question};
use crate::text::plural;
use crate::view::activity;
use crate::view::approval::{Approval, Place};
use crate::view::composer::Composer;
use crate::view::progress::{Now, Progress};
use crate::view::queue::Project;
use crate::view::report::ReportView;
use crate::view::standing::Standing;

/// Everything the page of a conversation shows.
#[derive(Debug, Serialize)]
pub struct Item<'a> {
    /// Its conversation.
    pub id: &'a str,
    /// Its name.
    pub title: &'a str,
    /// Where it works.
    pub project: Project,
    /// Its phase, for what changes with it.
    pub phase: Phase,
    /// The engine is answering.
    pub busy: bool,
    /// Last change, in Unix seconds.
    pub updated: f64,
    /// Where it stands.
    pub standing: Standing,
    /// Project, tasks and files, in one line.
    pub meta: String,
    /// What the engine does now, when no sheet says it.
    pub activity: Option<Activity<'a>>,
    /// What stands now and what is asked of the user.
    pub sheet: Option<Sheet<'a>>,
    /// Position in the log of a report already talked past: it is history there, not a decision.
    pub sheet_at: Option<usize>,
    /// The log can stay folded.
    pub log_folded: bool,
    /// The log, oldest first.
    pub messages: &'a [Message],
    /// The files that wait.
    pub approval: Option<Approval<'a>>,
    /// The line one writes in.
    pub composer: Composer,
    /// Tokens.
    pub usage: Option<Usage>,
}

/// What the engine is doing.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Activity<'a> {
    /// In plain words.
    pub plain: String,
    /// As the engine says it.
    pub raw: &'a str,
}

/// The block at the top of the page.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Sheet<'a> {
    /// Questions to answer before the plan.
    Questions {
        /// The questions.
        questions: &'a [Question],
    },
    /// A plan to approve.
    Plan {
        /// The plan.
        frame: &'a Frame,
        /// Its proof command already passes, so it would prove nothing.
        proves_nothing: bool,
    },
    /// A work in progress.
    Work {
        /// How far it is.
        progress: Progress<'a>,
        /// What it is on.
        now: Now<'a>,
        /// Start, in Unix seconds, 0 before it.
        started: f64,
    },
    /// A result.
    Report {
        /// How far it went.
        progress: Progress<'a>,
        /// The result itself.
        report: ReportView<'a>,
        /// Start, in Unix seconds.
        started: f64,
        /// End, in Unix seconds.
        ended: f64,
    },
}

impl<'a> Item<'a> {
    /// The page of a conversation. `place` tells where its accepted files go.
    pub fn of(c: &'a Conversation, place: Place) -> Self {
        let sheet_at = talked_past(c);
        let sheet = sheet(c);
        let project = Project::of(c.source.as_deref());
        Self {
            id: &c.id,
            title: &c.title,
            phase: c.phase,
            busy: c.busy,
            updated: c.updated,
            standing: Standing::of(c),
            meta: meta(c, &project.label),
            activity: (c.busy && !c.phase.under_way()).then(|| Activity {
                plain: if c.activity.is_empty() {
                    "Working on it".into()
                } else {
                    activity::plain(&c.activity)
                },
                raw: &c.activity,
            }),
            log_folded: sheet.is_some() && !c.busy && sheet_at.is_none() || c.phase.under_way(),
            sheet,
            sheet_at,
            messages: &c.messages,
            approval: Approval::of(c, place),
            composer: Composer::of(c),
            usage: c.usage,
            project,
        }
    }
}

/// What the page is about in this phase.
fn sheet(c: &Conversation) -> Option<Sheet<'_>> {
    let frame = c.frame.as_ref()?;
    let times = c
        .report
        .as_ref()
        .map(|report| (report.started, report.ended))
        .unwrap_or_default();
    match c.phase {
        // Being corrected: what stands on the page no longer holds.
        Phase::Questions | Phase::Ready if c.busy => None,
        Phase::Questions => Some(Sheet::Questions {
            questions: &frame.questions,
        }),
        Phase::Ready => Some(Sheet::Plan {
            frame,
            proves_nothing: frame.check_before == CheckBefore::Passes,
        }),
        Phase::Queued | Phase::Working => Some(Sheet::Work {
            progress: Progress::of(c),
            now: Now::of(c),
            started: times.0,
        }),
        Phase::Done | Phase::Blocked | Phase::OffTrack => Some(Sheet::Report {
            progress: Progress::of(c),
            report: ReportView::of(c.report.as_ref()?, frame),
            started: times.0,
            ended: times.1,
        }),
        Phase::Chat | Phase::Framing => None,
    }
}

/// Where the user spoke again after a finished work.
fn talked_past(c: &Conversation) -> Option<usize> {
    let ended = c
        .report
        .as_ref()
        .filter(|report| c.phase == Phase::Done && report.ended > 0.0)?
        .ended;
    c.messages
        .iter()
        .position(|message| message.role == Role::User && message.at > ended)
}

/// Project, tasks and files, in one line.
fn meta(c: &Conversation, project: &str) -> String {
    let mut parts = vec![project.to_owned()];
    if let Some(frame) = c.frame.as_ref().filter(|frame| !frame.tasks.is_empty()) {
        let done = frame.count(crate::plan::TaskStatus::Done);
        parts.push(format!("{done} of {} tasks done", frame.tasks.len()));
    }
    if !c.pending.is_empty() {
        parts.push(plural(c.pending.len(), "file") + " changed");
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{Outcome, Report};

    fn conversation(phase: Phase) -> Conversation {
        let report = Report {
            outcome: Outcome::Done,
            started: 1.0,
            ended: 5.0,
            ..Report::default()
        };
        Conversation {
            phase,
            frame: Some(Frame::default()),
            report: Some(report),
            ..Conversation::default()
        }
    }

    fn kind(c: &Conversation) -> String {
        let item = serde_json::to_value(Item::of(c, Place::default())).unwrap();
        item["sheet"]["kind"].as_str().unwrap_or("none").into()
    }

    #[test]
    fn each_phase_has_its_sheet() {
        for (phase, sheet) in [
            (Phase::Chat, "none"),
            (Phase::Framing, "none"),
            (Phase::Questions, "questions"),
            (Phase::Ready, "plan"),
            (Phase::Queued, "work"),
            (Phase::Working, "work"),
            (Phase::Done, "report"),
            (Phase::Blocked, "report"),
        ] {
            assert_eq!(kind(&conversation(phase)), sheet, "{phase:?}");
        }
        let corrected = Conversation {
            busy: true,
            ..conversation(Phase::Ready)
        };
        assert_eq!(kind(&corrected), "none");
    }

    #[test]
    fn a_report_talked_past_takes_its_place_in_the_log() {
        let mut c = conversation(Phase::Done);
        c.say(Role::User, "do it", 0.5);
        let fresh = Item::of(&c, Place::default());
        assert!(fresh.sheet_at.is_none() && fresh.log_folded);
        c.say(Role::User, "thanks", 6.0);
        let past = Item::of(&c, Place::default());
        assert_eq!((past.sheet_at, past.log_folded), (Some(1), false));
    }

    #[test]
    fn the_activity_is_said_once() {
        let mut c = Conversation {
            busy: true,
            activity: "read /work/a".into(),
            ..conversation(Phase::Chat)
        };
        assert_eq!(
            Item::of(&c, Place::default()).activity.unwrap().plain,
            "Reading a"
        );
        c.phase = Phase::Working;
        assert!(Item::of(&c, Place::default()).activity.is_none());
    }
}
