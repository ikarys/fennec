//! How far a work is: a mark per task, the current one, and what it is about to give.

use std::borrow::Cow;

use serde::Serialize;

use crate::conversation::{Conversation, Phase};
use crate::plan::{Frame, Task, TaskStatus};
use crate::text::plural;
use crate::view::activity;
use crate::view::canvas::Hand;
use crate::view::parts::{self, Sight};
use crate::view::steps::Work;

/// The progress of a work.
#[derive(Debug, PartialEq, Serialize)]
pub struct Progress<'a> {
    /// One mark per task, a single one for a work in one piece.
    pub marks: Vec<Mark>,
    /// Where it is, in words; "" for a work in one piece.
    pub text: String,
    /// The tasks, as they stand.
    pub tasks: Vec<TaskView<'a>>,
    /// What was done for a work in one piece.
    pub work: Option<Work>,
    /// Position of the task being done, or the next one.
    pub current: Option<usize>,
    /// It still runs, or waits in line.
    pub under_way: bool,
    /// The tasks are worth reading with the result: some of them wait, or went wrong.
    pub lists: bool,
}

/// A task, with what was done for it.
#[derive(Debug, PartialEq, Serialize)]
pub struct TaskView<'a> {
    /// The task.
    #[serde(flatten)]
    pub task: Cow<'a, Task>,
    /// What was done for it, `None` before anything.
    pub work: Option<Work>,
    /// Who it goes through, in a team.
    pub hands: Vec<Hand>,
    /// How many times it was sent back.
    pub back: usize,
    /// The one it waits for, when that one cannot go on. "" otherwise.
    pub after: &'a str,
    /// What it gave, to look at.
    pub shows: Option<Sight<'a>>,
}

/// How a step is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    /// Not there yet.
    Todo,
    /// Being done.
    Now,
    /// Proved.
    Done,
    /// Waits for the user.
    Needs,
    /// Went wrong.
    Bad,
}

impl<'a> Progress<'a> {
    /// Reads it from a conversation.
    pub fn of(c: &'a Conversation) -> Self {
        if let Some(team) = parts::progress(c) {
            return team;
        }
        let tasks = tasks(c);
        let current = current(c);
        let done = tasks
            .iter()
            .filter(|task| task.status == TaskStatus::Done)
            .count();
        let (name, unit) = if c.is_work() {
            ("Step", "step")
        } else {
            ("Task", "task")
        };
        let text = match (tasks.len(), current) {
            (0, _) => String::new(),
            (all, Some(at)) => format!("{name} {} of {all}", at + 1),
            (all, None) if done == all => plural(done, unit) + " done",
            (all, None) => format!("{done} of {all} {unit}s done"),
        };
        let work = |id: &str| c.did.get(id).and_then(|steps| Work::of(steps));
        let tasks = tasks.iter().map(|task| TaskView {
            task: Cow::Borrowed(task),
            work: work(&task.id),
            hands: Vec::new(),
            back: 0,
            after: "",
            shows: None,
        });
        Self {
            marks: marks(c),
            text,
            tasks: tasks.collect(),
            work: work(""),
            current,
            under_way: c.phase.under_way(),
            lists: false,
        }
    }
}

/// The tasks of a work.
fn tasks(c: &Conversation) -> &[Task] {
    c.frame.as_ref().map_or(&[], |frame| &frame.tasks)
}

/// Position of the task being done, or the next one.
fn current(c: &Conversation) -> Option<usize> {
    let frame = c.frame.as_ref().filter(|_| c.phase.under_way());
    frame.and_then(Frame::current)
}

/// One mark per task, a single one for a work in one piece.
pub fn marks(c: &Conversation) -> Vec<Mark> {
    let (tasks, current) = (tasks(c), current(c));
    let works = c.phase == Phase::Working;
    let marks = tasks.iter().enumerate().map(|(at, task)| {
        if works && current == Some(at) {
            Mark::Now
        } else {
            Mark::of(task.status)
        }
    });
    let mut marks: Vec<Mark> = marks.collect();
    if tasks.is_empty() || (works && current.is_none()) {
        marks.push(whole(c.phase));
    }
    marks
}

impl Mark {
    /// The mark of a task that is not the current one.
    pub fn of(status: TaskStatus) -> Self {
        match status {
            TaskStatus::Done => Self::Done,
            TaskStatus::Blocked => Self::Needs,
            TaskStatus::Failed => Self::Bad,
            TaskStatus::Todo | TaskStatus::Doing | TaskStatus::Dropped => Self::Todo,
        }
    }
}

/// The mark of the whole work.
pub(super) fn whole(phase: Phase) -> Mark {
    match phase {
        Phase::Working => Mark::Now,
        Phase::Done => Mark::Done,
        Phase::Blocked => Mark::Needs,
        Phase::OffTrack => Mark::Bad,
        _ => Mark::Todo,
    }
}

/// What is being done now.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Now<'a> {
    /// The task, or the goal of a work in one piece.
    pub title: &'a str,
    /// What it will give.
    pub gives: &'a str,
    /// What the engine is doing, in plain words.
    pub step: String,
}

impl<'a> Now<'a> {
    /// Reads it from a conversation.
    pub fn of(c: &'a Conversation) -> Self {
        let step = match c.phase {
            Phase::Queued => "Waiting for its turn".into(),
            _ if c.activity.is_empty() => "Working on it".into(),
            _ => activity::plain(&c.activity),
        };
        let Some(frame) = &c.frame else {
            return Self {
                title: "",
                gives: "",
                step,
            };
        };
        let (title, gives) = match frame.current().and_then(|at| frame.tasks.get(at)) {
            Some(task) => (task.title.as_str(), task.proof.as_str()),
            None if frame.tasks.is_empty() => (frame.goal.as_str(), frame.proof.as_str()),
            None => ("Checking the whole result", frame.proof.as_str()),
        };
        Self { title, gives, step }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(phase: Phase, statuses: &[TaskStatus]) -> Conversation {
        let tasks = statuses
            .iter()
            .map(|status| Task {
                status: *status,
                title: "t".into(),
                ..Task::default()
            })
            .collect();
        let frame = Frame {
            goal: "goal".into(),
            proof: "proof".into(),
            tasks,
            ..Frame::default()
        };
        Conversation {
            phase,
            frame: Some(frame),
            ..Conversation::default()
        }
    }

    #[test]
    fn a_list_shows_the_current_task() {
        let c = work(
            Phase::Working,
            &[TaskStatus::Done, TaskStatus::Doing, TaskStatus::Todo],
        );
        let progress = Progress::of(&c);
        assert_eq!(progress.marks, [Mark::Done, Mark::Now, Mark::Todo]);
        assert_eq!(
            (progress.text.as_str(), progress.current),
            ("Task 2 of 3", Some(1))
        );
        assert_eq!(Now::of(&c).title, "t");
    }

    #[test]
    fn the_last_check_has_its_own_mark() {
        let c = work(Phase::Working, &[TaskStatus::Done, TaskStatus::Done]);
        assert_eq!(Progress::of(&c).marks, [Mark::Done, Mark::Done, Mark::Now]);
        assert_eq!(
            (Now::of(&c).title, Now::of(&c).gives),
            ("Checking the whole result", "proof")
        );
    }

    #[test]
    fn an_ended_work_counts_what_was_done() {
        let c = work(Phase::Blocked, &[TaskStatus::Done, TaskStatus::Blocked]);
        let progress = Progress::of(&c);
        assert_eq!(
            (progress.text.as_str(), progress.current),
            ("1 of 2 tasks done", None)
        );
        assert_eq!(progress.marks, [Mark::Done, Mark::Needs]);
        assert_eq!(
            Progress::of(&work(Phase::Done, &[TaskStatus::Done, TaskStatus::Done])).text,
            "2 tasks done"
        );
    }

    #[test]
    fn a_work_in_one_piece_is_one_mark() {
        let c = work(Phase::OffTrack, &[]);
        assert_eq!(
            (Progress::of(&c).marks, Progress::of(&c).text),
            (vec![Mark::Bad], String::new())
        );
        let queued = work(Phase::Queued, &[]);
        let now = Now::of(&queued);
        assert_eq!(
            (now.title, now.step.as_str()),
            ("goal", "Waiting for its turn")
        );
    }
}
