//! One conversation as its page shows it.

use serde::Serialize;

use crate::conversation::{Conversation, Phase, Role, Usage};
use crate::plan::{CheckBefore, Frame, Question};
use crate::prepared::Prepared;
use crate::text::plural;
use crate::view::activity;
use crate::view::approval::{Approval, Place};
use crate::view::composer::Composer;
use crate::view::entry::Project;
use crate::view::failure::Failure;
use crate::view::filed::FiledView;
use crate::view::job::JobView;
use crate::view::parts::{self, Board};
use crate::view::progress::{Now, Progress};
use crate::view::report::ReportView;
use crate::view::said::{self, Said};
use crate::view::standing::Standing;
use crate::view::tabs::{self, Part, Tab};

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
    /// It answered since the user last looked: who shows it says so.
    pub unseen: bool,
    /// Project, branch, tasks and files, in one line.
    pub meta: String,
    /// The parts of its page.
    pub tabs: Vec<Tab>,
    /// The part to open first. What is asked of the user is at its end.
    pub front: Part,
    /// What it starts from, when it waits for the user to start it.
    pub prepared: Option<&'a Prepared>,
    /// What the engine does now, when no sheet says it.
    pub activity: Option<Activity<'a>>,
    /// What only the user can settle, before anything else.
    pub questions: &'a [Question],
    /// What stands now and what is asked of the user.
    pub sheet: Option<Sheet<'a>>,
    /// The start of its last answer, for a user who looks at another part than the log.
    pub reply: Option<String>,
    /// The log, oldest first.
    pub messages: Vec<Said<'a>>,
    /// The files that wait.
    pub approval: Option<Approval<'a>>,
    /// What went in the folder already, the newest first.
    pub filed: Vec<FiledView<'a>>,
    /// The factory has it: it is not a session of the user.
    pub factory: bool,
    /// Who has it, and what each one did, when a team does.
    pub job: Option<JobView<'a>>,
    /// The line one writes in.
    pub composer: Composer<'a>,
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
    /// A plan to approve.
    Plan {
        /// The plan.
        frame: &'a Frame,
        /// Its proof command already passes, so it would prove nothing.
        proves_nothing: bool,
    },
    /// A work in progress.
    Work {
        /// What was agreed.
        frame: &'a Frame,
        /// How far it is.
        progress: Progress<'a>,
        /// What it is on.
        now: Now<'a>,
        /// Start, in Unix seconds, 0 before it.
        started: f64,
    },
    /// A result.
    Report {
        /// What was agreed.
        frame: &'a Frame,
        /// How far it went.
        progress: Progress<'a>,
        /// What the user keeps or sends back, when a team made it.
        board: Option<Box<Board<'a>>>,
        /// The result itself.
        report: ReportView<'a>,
        /// Start, in Unix seconds.
        started: f64,
        /// End, in Unix seconds.
        ended: f64,
    },
}

impl<'a> Item<'a> {
    /// The page of a conversation. `place` tells where its accepted files go, `previews` how many things it made to
    /// look at.
    pub fn of(c: &'a Conversation, place: Place, previews: usize) -> Self {
        let sheet = sheet(c);
        let front = tabs::front(c, sheet.as_ref());
        let project = Project::of(c.source.as_deref());
        let filed = FiledView::all(c, &place.unsent);
        Self {
            id: &c.id,
            title: &c.title,
            phase: c.phase,
            busy: c.busy,
            updated: c.updated,
            standing: Standing::of(c),
            unseen: c.unseen(),
            meta: meta(c, &project.label, &place),
            tabs: tabs::of(c, sheet.as_ref(), previews),
            front,
            prepared: c.prepared.as_ref(),
            activity: (c.busy && !c.phase.under_way()).then(|| Activity {
                plain: if c.activity.is_empty() {
                    "Working on it".into()
                } else {
                    activity::plain(&c.activity)
                },
                raw: &c.activity,
            }),
            reply: reply(c, front),
            questions: c.questions(),
            sheet,
            messages: said::all(c),
            approval: Approval::of(c, place),
            filed,
            factory: c.is_work(),
            job: JobView::of(c),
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
        Phase::Ready if c.busy => None,
        Phase::Ready => Some(Sheet::Plan {
            frame,
            proves_nothing: frame.check_before == CheckBefore::Passes,
        }),
        Phase::Queued | Phase::Working => Some(Sheet::Work {
            frame,
            progress: Progress::of(c),
            now: Now::of(c),
            started: times.0,
        }),
        // Once decided it stays to be read, without what it asked.
        Phase::Chat if times.1 == 0.0 => None,
        Phase::Chat | Phase::Done | Phase::Blocked | Phase::OffTrack => {
            let mut report = ReportView::of(c.report.as_ref()?, frame);
            if c.phase == Phase::Chat {
                report.options = &[];
            }
            Some(Sheet::Report {
                frame,
                progress: Progress::of(c),
                board: Board::of(c).map(Box::new),
                report,
                started: times.0,
                ended: times.1,
            })
        }
        Phase::Framing | Phase::Questions => None,
    }
}

/// The first line of the last thing said to the user, unless what stands in `front` came after it.
fn reply(c: &Conversation, front: Part) -> Option<String> {
    let mut said = c.messages.iter();
    let last = said.rfind(|one| one.ran.is_none()).filter(|_| !c.busy)?;
    let since = match (front, &c.report) {
        (Part::Now, Some(report)) => report.ended,
        (Part::Now, None) => c.planned_at,
        _ => 0.0,
    };
    let text = (last.role != Role::User && last.at > since).then_some(last.text.as_str())?;
    let text = text.lines().find(|line| !line.trim().is_empty())?;
    Some(if last.failed {
        Failure::read(text).said
    } else {
        text.to_owned()
    })
}

/// Project, branch, tasks and files, in one line.
fn meta(c: &Conversation, project: &str, place: &Place) -> String {
    let mut said = vec![project.to_owned()];
    if let Some(git) = place.git.as_ref().filter(|git| !git.branch.is_empty()) {
        said.push(git.branch.clone());
    }
    if let Some(count) = parts::count(c) {
        said.push(count.words());
    }
    if !c.pending.is_empty() {
        said.push(plural(c.pending.len(), "file") + " changed");
    }
    said.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Choice;
    use crate::report::{Outcome, Report};
    use crate::view::approval::Git;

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
        let item = serde_json::to_value(Item::of(c, Place::default(), 0)).unwrap();
        item["sheet"]["kind"].as_str().unwrap_or("none").into()
    }

    #[test]
    fn each_phase_has_its_sheet() {
        for (phase, sheet) in [
            (Phase::Chat, "report"),
            (Phase::Framing, "none"),
            (Phase::Questions, "none"),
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
    fn a_result_stays_to_be_read_once_decided_and_asks_nothing_more() {
        let mut c = conversation(Phase::Chat);
        let report = c.report.as_mut().unwrap();
        report.outcome = Outcome::Blocked;
        report.options = vec![Choice::default()];
        let Some(Sheet::Report { report, .. }) = sheet(&c) else {
            panic!("no result");
        };
        assert!(report.options.is_empty());
        c.report.as_mut().unwrap().ended = 0.0;
        assert!(sheet(&c).is_none(), "nothing ended yet");
    }

    #[test]
    fn the_last_answer_is_said_away_from_the_log() {
        let mut c = conversation(Phase::Chat);
        c.say(Role::User, "make it blue", 1.0);
        let reply = |c: &Conversation| Item::of(c, Place::default(), 0).reply;
        assert_eq!(reply(&c), None);
        c.say(Role::Agent, "\nIt is blue.\nAnything else?", 2.0);
        assert_eq!(reply(&c).unwrap(), "It is blue.");
        c.phase = Phase::Ready;
        c.planned_at = 3.0;
        let report = c.report.take();
        assert_eq!(reply(&c), None, "the plan came after it");
        c.say(Role::User, "why blue?", 4.0);
        c.say(Role::Agent, "It is calm.", 5.0);
        assert_eq!(reply(&c).unwrap(), "It is calm.");
        c.say(Role::System, "Engine error: gone", 6.0);
        assert_eq!(reply(&c).unwrap(), "Engine error: gone");
        (c.phase, c.report) = (Phase::Done, report);
        assert_eq!(reply(&c).unwrap(), "Engine error: gone");
        if let Some(report) = &mut c.report {
            report.ended = 6.0;
        }
        assert_eq!(reply(&c), None, "the result came after it");
    }

    #[test]
    fn the_branch_is_said_when_there_is_one() {
        let on = |branch: &str| Place {
            git: Some(Git {
                branch: branch.into(),
                refusal: String::new(),
            }),
            ..Place::default()
        };
        let c = conversation(Phase::Chat);
        let meta = |place| Item::of(&c, place, 0).meta;
        assert_eq!(meta(on("main")), format!("{} · main", meta(on(""))));
    }

    #[test]
    fn the_activity_is_said_once() {
        let mut c = Conversation {
            busy: true,
            activity: "read /work/a".into(),
            ..conversation(Phase::Chat)
        };
        assert_eq!(
            Item::of(&c, Place::default(), 0).activity.unwrap().plain,
            "Reading a"
        );
        c.phase = Phase::Working;
        assert!(Item::of(&c, Place::default(), 0).activity.is_none());
    }
}
