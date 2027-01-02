//! The parts of the page of a conversation: which ones there are, and the one to open first.

use serde::Serialize;

use crate::conversation::{Conversation, Phase, Role};
use crate::view::item::Sheet;

/// A part of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// What stands now: the questions, the plan, the work or its result.
    Now,
    /// What it made, to look at.
    Preview,
    /// The files that wait, and those that went in the folder.
    Files,
    /// The tasks of a work that ended.
    Tasks,
    /// Who passes a work of the factory to whom.
    Workflow,
    /// What was said.
    Log,
}

/// One tab.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Tab {
    /// What it opens.
    pub part: Part,
    /// Its name.
    pub label: &'static str,
    /// How many things it holds, when it matters.
    pub count: Option<usize>,
    /// It waits for the word of the user.
    pub calls: bool,
}

/// The parts of a conversation that made `previews` things to look at, in their order.
pub fn of(c: &Conversation, sheet: Option<&Sheet<'_>>, previews: usize) -> Vec<Tab> {
    let started = c.prepared.is_none();
    let follows = c.job.as_ref().is_some_and(|job| job.graph.is_some());
    let tasks = match sheet {
        // A plan and a work show them already, and the steps of a workflow have their own part.
        _ if follows => 0,
        Some(Sheet::Report { progress, .. }) => progress.tasks.len(),
        _ => 0,
    };
    let counted = |part, label, count| {
        (count > 0).then_some(Tab {
            part,
            label,
            count: Some(count),
            calls: false,
        })
    };
    let plain = |part, label| Tab {
        part,
        label,
        count: None,
        calls: part == Part::Now && c.to_decide(),
    };
    [
        started.then(|| plain(Part::Log, "Chat")),
        now(c, sheet).map(|label| plain(Part::Now, label)),
        counted(Part::Preview, "Preview", previews).filter(|_| started),
        counted(Part::Files, "Files", c.pending.len())
            .or_else(|| (!c.filed.is_empty()).then(|| plain(Part::Files, "Files"))),
        counted(Part::Tasks, "Tasks", tasks),
        follows.then(|| plain(Part::Workflow, "Workflow")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The part to open first: what waits for the user, or what they last talked about.
pub fn front(c: &Conversation, sheet: Option<&Sheet<'_>>) -> Part {
    if now(c, sheet).is_some() && !talked_past(c) {
        Part::Now
    } else {
        Part::Log
    }
}

/// Name of what stands now, `None` when the talk is all there is.
fn now(c: &Conversation, sheet: Option<&Sheet<'_>>) -> Option<&'static str> {
    match sheet {
        _ if c.prepared.is_some() => Some("Request"),
        None => (c.phase == Phase::Questions && !c.busy).then_some("Questions"),
        Some(Sheet::Plan { .. }) => Some("Plan"),
        Some(Sheet::Work { .. }) => Some("Work"),
        Some(Sheet::Report { board: Some(_), .. }) => Some("Your turn"),
        Some(Sheet::Report { .. }) if c.phase == Phase::Blocked => Some("Question"),
        Some(Sheet::Report { .. }) => Some("Result"),
    }
}

/// Whether the user decided, or spoke again after a finished work: its report is history, not a decision.
fn talked_past(c: &Conversation) -> bool {
    if c.phase == Phase::Chat && c.report.is_some() {
        return true;
    }
    let ended = c
        .report
        .as_ref()
        .filter(|report| c.phase == Phase::Done && report.ended > 0.0)
        .map(|report| report.ended);
    ended.is_some_and(|ended| {
        c.messages
            .iter()
            .any(|message| message.role == Role::User && message.at > ended)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::{Change, ChangeKind};
    use crate::filed::Filed;
    use crate::plan::{Frame, Question, Task};
    use crate::prepared::Prepared;
    use crate::report::Report;
    use crate::view::approval::Place;
    use crate::view::item::Item;

    fn conversation(phase: Phase) -> Conversation {
        Conversation {
            phase,
            frame: Some(Frame {
                tasks: vec![Task::default()],
                ..Frame::default()
            }),
            report: Some(Report {
                ended: 5.0,
                ..Report::default()
            }),
            ..Conversation::default()
        }
    }

    /// The names of the tabs, with the one to open first between brackets.
    fn drawn(c: &Conversation, previews: usize) -> String {
        let item = Item::of(c, Place::default(), previews);
        let name = |tab: &Tab| {
            let count = tab.count.map_or(String::new(), |count| count.to_string());
            if tab.part == item.front {
                format!("[{}{count}]", tab.label)
            } else {
                format!("{}{count}", tab.label)
            }
        };
        item.tabs.iter().map(name).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn what_waits_for_the_user_opens_first() {
        for (phase, tabs) in [
            (Phase::Chat, "[Chat] Result Tasks1"),
            (Phase::Framing, "[Chat]"),
            (Phase::Questions, "Chat [Questions]"),
            (Phase::Ready, "Chat [Plan]"),
            (Phase::Queued, "Chat [Work]"),
            (Phase::Working, "Chat [Work]"),
            (Phase::Blocked, "Chat [Question] Tasks1"),
            (Phase::OffTrack, "Chat [Result] Tasks1"),
            (Phase::Done, "Chat [Result] Tasks1"),
        ] {
            assert_eq!(drawn(&conversation(phase), 0), tabs, "{phase:?}");
        }
    }

    #[test]
    fn a_prepared_session_only_has_its_request() {
        let mut c = Conversation::default();
        c.prepare(Prepared::default());
        assert_eq!(drawn(&c, 1), "[Request]");
    }

    #[test]
    fn what_was_made_and_what_waits_have_their_tabs() {
        let mut c = conversation(Phase::Done);
        c.pending.push(Change::new("a", ChangeKind::Added));
        assert_eq!(drawn(&c, 2), "Chat [Result] Preview2 Files1 Tasks1");
        c.file(Filed::default());
        assert_eq!(drawn(&c, 0), "Chat [Result] Files1 Tasks1");
        c.pending.clear();
        assert_eq!(drawn(&c, 0), "Chat [Result] Files Tasks1", "to look at");
    }

    #[test]
    fn a_report_talked_past_leaves_the_front_to_the_talk() {
        let mut c = conversation(Phase::Done);
        c.say(Role::User, "do it", 0.5);
        assert_eq!(drawn(&c, 0), "Chat [Result] Tasks1");
        c.say(Role::User, "thanks", 6.0);
        assert_eq!(drawn(&c, 0), "[Chat] Result Tasks1");
    }

    #[test]
    fn a_question_of_the_talk_is_read_with_what_was_said() {
        let mut c = conversation(Phase::Chat);
        c.asked.push(Question::default());
        assert_eq!(drawn(&c, 0), "[Chat] Result Tasks1");
        let corrected = Conversation {
            busy: true,
            ..conversation(Phase::Questions)
        };
        assert_eq!(drawn(&corrected, 0), "[Chat]");
    }
}
