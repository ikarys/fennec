//! A session in one line, and the project it is in.

use serde::Serialize;

use crate::conversation::{Conversation, Phase};
use crate::text::plural;
use crate::view::care::Care;
use crate::view::mark::Mark;
use crate::view::parts;
use crate::view::search::Found;
use crate::view::standing::{Bucket, Standing};

/// Key of the conversations that work in no folder.
pub const NO_FOLDER: &str = "none";

/// A folder conversations work in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    /// The folder, or `NO_FOLDER`.
    pub key: String,
    /// The folder a new request of this project works in, "" for none.
    pub folder: String,
    /// Its last name.
    pub label: String,
    /// What it is known by at a glance.
    pub mark: Mark,
}

impl Project {
    /// The project of a conversation.
    pub fn of(source: Option<&str>) -> Self {
        let label = source
            .and_then(|path| path.trim_end_matches('/').rsplit('/').next())
            .unwrap_or("No folder");
        Self {
            key: source.unwrap_or(NO_FOLDER).into(),
            folder: source.unwrap_or_default().into(),
            label: label.into(),
            mark: Mark::of(source.unwrap_or(NO_FOLDER)),
        }
    }

    /// The project that has this key.
    pub fn named(key: &str) -> Self {
        Self::of(Some(key).filter(|key| *key != NO_FOLDER))
    }
}

/// One line of the tree.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    /// Its conversation.
    pub id: String,
    /// Its name.
    pub title: String,
    /// Name of its project.
    pub project: String,
    /// Where it stands.
    pub standing: Standing,
    /// What it waits for, "" when it waits for nothing.
    pub hint: String,
    /// Tasks done, as "2/5"; "" without tasks.
    pub count: String,
    /// What it holds, in one line.
    pub meta: String,
    /// Last change, in whole seconds.
    pub updated: u64,
    /// Where the words the user looks for are, when they are in a message.
    pub found: Option<Found>,
    /// What can be done to keep it in order.
    pub care: Care,
}

impl Entry {
    /// The line of a conversation. `archived` when the user put it away.
    pub(super) fn of(c: &Conversation, archived: bool) -> Self {
        let standing = Standing::of(c);
        let asked = c.questions().first().map(|question| question.q.as_str());
        let plan = c.frame.as_ref().filter(|_| c.phase == Phase::Ready);
        let question = asked
            .or(plan.map(|frame| frame.goal.as_str()))
            .or(c.report.as_ref().map(|report| report.question.as_str()))
            .unwrap_or_default();
        let files = if c.undecided() {
            plural(c.pending.len(), "file") + " to decide"
        } else {
            String::new()
        };
        let count = parts::count(c);
        let project = Project::of(c.source.as_deref()).label;
        let progress = count
            .as_ref()
            .map(|count| format!("{} of {}", count.done, plural(count.all, count.unit)))
            .unwrap_or_default();
        let meta = [project.as_str(), &progress, &files]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        Self {
            id: c.id.clone(),
            title: c.title.clone(),
            hint: match standing.bucket {
                // Plain words on a line: the page writes no code there.
                Bucket::Needs if !question.is_empty() => question.replace('`', ""),
                Bucket::Needs => files.clone(),
                _ => String::new(),
            },
            count: count
                .map(|count| format!("{}/{}", count.done, count.all))
                .unwrap_or_default(),
            meta: meta.join(" · "),
            updated: seconds(c.updated),
            project,
            standing,
            found: None,
            care: Care::of(c, archived),
        }
    }
}

/// Whole seconds: a page only shows ages. The value is a clock reading, never negative nor huge.
pub(super) fn seconds(at: f64) -> u64 {
    std::time::Duration::try_from_secs_f64(at)
        .unwrap_or_default()
        .as_secs()
}

/// Rank of a phase: the most pressing first.
pub(super) fn urgency(phase: Phase) -> u8 {
    match phase {
        Phase::Blocked | Phase::Working => 0,
        Phase::OffTrack | Phase::Queued => 1,
        Phase::Questions | Phase::Framing => 2,
        Phase::Ready => 3,
        Phase::Done => 4,
        Phase::Chat => 5,
    }
}

/// Project key of a conversation.
pub fn key_of(c: &Conversation) -> &str {
    c.source.as_deref().unwrap_or(NO_FOLDER)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::{Change, ChangeKind};
    use crate::plan::{Frame, Question, Task, TaskStatus};
    use crate::report::Report;

    #[test]
    fn a_line_says_what_it_waits_for() {
        let mut c = Conversation::new("a".into(), Some("/h/site".into()), 1.9);
        c.phase = Phase::Done;
        c.pending = vec![Change::new("x", ChangeKind::Added); 2];
        let task = |status| Task {
            status,
            ..Task::default()
        };
        c.frame = Some(Frame {
            tasks: vec![task(TaskStatus::Done), task(TaskStatus::Dropped)],
            ..Frame::default()
        });
        let line = Entry::of(&c, false);
        assert_eq!(
            (line.hint.as_str(), line.count.as_str(), line.updated),
            ("2 files to decide", "1/2", 1)
        );
        c.source = None;
        assert_eq!(
            Entry::of(&c, false).hint,
            "",
            "no folder to put them in: nothing to decide"
        );
        assert_eq!(line.meta, "site · 1 of 2 tasks · 2 files to decide");
        c.phase = Phase::Blocked;
        c.report = Some(Report {
            question: "which?".into(),
            ..Report::default()
        });
        assert_eq!(Entry::of(&c, false).hint, "which?");
        c.phase = Phase::Ready;
        c.frame = Some(Frame {
            goal: "A `shop`".into(),
            ..Frame::default()
        });
        assert_eq!(Entry::of(&c, false).hint, "A shop");
        c.asked = vec![Question {
            q: "which colour?".into(),
            ..Question::default()
        }];
        assert_eq!(Entry::of(&c, false).hint, "which colour?");
        c.busy = true;
        assert_eq!(Entry::of(&c, false).hint, "");
    }
}
