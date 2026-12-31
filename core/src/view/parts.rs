//! What a team lent to a session shows: a line per part with who goes through it, and the result the user decides on.

use std::borrow::Cow;
use std::collections::BTreeSet;

use serde::Serialize;

use crate::conversation::{Conversation, Phase};
use crate::factory::graph::ME;
use crate::factory::job::Job;
use crate::handed;
use crate::plan::{Frame, Task, TaskStatus};
use crate::text::{capital, plural};
use crate::view::canvas::{Face, Hand};
use crate::view::progress::{Mark, Progress, TaskView, whole};
use crate::view::steps::Work;

/// A file that shows what somebody made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Sight<'a> {
    /// Its path in the folder.
    pub path: &'a str,
    /// It can be seen at once.
    pub picture: bool,
}

impl<'a> Sight<'a> {
    /// The file at this path.
    fn at(path: &'a str) -> Self {
        Self {
            path,
            picture: handed::is_picture(path),
        }
    }
}

/// A line of the work: a part with all its steps, or a step done once.
struct Line<'a> {
    /// The part, as the user approved it. `None` for a step done once.
    part: Option<&'a Task>,
    /// Its steps, none before the work starts.
    steps: Vec<&'a Task>,
}

impl<'a> Line<'a> {
    /// The lines of a work, in their order.
    fn all(job: &'a Job, frame: &'a Frame) -> Vec<Self> {
        if job.drawn.is_none() {
            // Not started: its tasks are the parts themselves.
            let part = |part| Self {
                part: Some(part),
                steps: Vec::new(),
            };
            return frame.tasks.iter().map(part).collect();
        }
        let mut lines: Vec<Self> = Vec::new();
        for step in &frame.tasks {
            let own = job.part_of(&step.id);
            let known = |line: &&mut Self| line.part.is_some_and(|part| part.id == own);
            if let Some(line) = lines.iter_mut().find(known) {
                line.steps.push(step);
                continue;
            }
            lines.push(Self {
                part: job.parts.iter().find(|part| part.id == own),
                steps: vec![step],
            });
        }
        lines
    }

    /// Where it stands. `now` is the step somebody is on.
    fn status(&self, now: Option<&str>) -> TaskStatus {
        let any = |status| self.steps.iter().any(|step| step.status == status);
        if self.steps.is_empty() {
            TaskStatus::Todo
        } else if any(TaskStatus::Blocked) {
            TaskStatus::Blocked
        } else if any(TaskStatus::Failed) {
            TaskStatus::Failed
        } else if self.steps.iter().all(|step| step.status.settled()) {
            TaskStatus::Done
        } else if self.holds(now) {
            TaskStatus::Doing
        } else {
            TaskStatus::Todo
        }
    }

    /// Whether this step is one of its own.
    fn holds(&self, step: Option<&str>) -> bool {
        self.steps.iter().any(|one| Some(one.id.as_str()) == step)
    }

    /// The file that shows what it gave. Who only reads may name another one.
    fn shows(&self, c: &Conversation, job: &'a Job) -> Option<Sight<'a>> {
        let mut makers = self.steps.iter().rev().filter(|step| c.made(step));
        makers.find_map(|step| job.shown(&step.id)).map(Sight::at)
    }

    /// The part that has to go on first, when what blocks it is there.
    fn waits_for(&self, job: &'a Job, frame: &'a Frame) -> &'a str {
        let mut seen = BTreeSet::new();
        let mut left: Vec<&str> = self.steps.iter().map(|step| step.id.as_str()).collect();
        while let Some(task) = left.pop().and_then(|id| frame.task(id)) {
            if !seen.insert(task.id.as_str()) {
                continue;
            }
            if matches!(task.status, TaskStatus::Blocked | TaskStatus::Failed) {
                return job.title_of(job.part_of(&task.id)).unwrap_or_default();
            }
            left.extend(task.after.iter().map(String::as_str));
        }
        ""
    }

    /// The same, as a task of the list.
    fn view(
        &self,
        c: &Conversation,
        job: &'a Job,
        frame: &'a Frame,
        now: Option<&str>,
    ) -> TaskView<'a> {
        let status = self.status(now);
        let task = match (self.part, self.steps.first()) {
            (Some(part), _) => {
                let mut makers = self.steps.iter().rev().filter(|step| c.made(step));
                let summary = makers.find(|step| !step.summary.is_empty());
                Cow::Owned(Task {
                    status,
                    summary: summary.map_or_else(String::new, |step| step.summary.clone()),
                    ..part.clone()
                })
            }
            (None, Some(step)) => Cow::Owned(Task {
                status,
                ..(*step).clone()
            }),
            (None, None) => Cow::Owned(Task::default()),
        };
        let hand = |step: &&Task| Hand {
            face: Face::find(&job.team, &step.who),
            mark: if Some(step.id.as_str()) == now {
                Mark::Now
            } else {
                Mark::of(step.status)
            },
        };
        let back = job.trail.iter().filter(|pass| {
            let own = |id: &String| self.holds(Some(id));
            !pass.ok && pass.back.iter().any(own)
        });
        let did = self.steps.iter().filter_map(|step| c.did.get(&step.id));
        let did: Vec<_> = did.flatten().cloned().collect();
        TaskView {
            work: Work::of(&did),
            // What the user added is done by the agent of the session: it has no portrait.
            hands: self
                .steps
                .iter()
                .filter(|step| !step.who.is_empty())
                .map(hand)
                .collect(),
            back: back.count(),
            after: if status == TaskStatus::Todo {
                self.waits_for(job, frame)
            } else {
                ""
            },
            shows: self.shows(c, job).filter(|_| status == TaskStatus::Done),
            task,
        }
    }
}

/// The step somebody is on, or the next one.
fn current(c: &Conversation) -> Option<&Task> {
    let frame = c.frame.as_ref().filter(|_| c.phase.under_way())?;
    frame.tasks.get(frame.current()?)
}

/// How far a team lent to a session is. `None` when there is no such team, or nothing to count.
pub(super) fn progress(c: &Conversation) -> Option<Progress<'_>> {
    let (job, frame) = (c.lent()?, c.frame.as_ref()?);
    let lines = Line::all(job, frame);
    if lines.is_empty() {
        return None;
    }
    let works = c.phase == Phase::Working;
    let turn = current(c);
    let now = turn.filter(|_| works).map(|step| step.id.as_str());
    let tasks: Vec<TaskView<'_>> = lines
        .iter()
        .map(|line| line.view(c, job, frame, now))
        .collect();
    let at = lines
        .iter()
        .position(|line| line.holds(turn.map(|step| step.id.as_str())));
    let mut marks: Vec<Mark> = tasks
        .iter()
        .enumerate()
        .map(|(n, task)| {
            if works && at == Some(n) {
                Mark::Now
            } else {
                Mark::of(task.task.status)
            }
        })
        .collect();
    if works && at.is_none() {
        marks.push(whole(c.phase));
    }
    let count = Count::of(job, &lines);
    let who = turn
        .filter(|step| !step.who.is_empty())
        .map(|step| job.name_of(&step.who));
    let text = match at {
        Some(at) if lines[at].part.is_some() == count.parts => {
            let before = lines[..at].iter();
            let before = before
                .filter(|line| line.part.is_some() == count.parts)
                .count();
            let place = format!("{} {} of {}", capital(count.unit), before + 1, count.all);
            who.map_or(place.clone(), |who| format!("{place} · {who}"))
        }
        // A step done once is not one of the parts: who does it tells more.
        Some(_) => who.map(capital).unwrap_or_default(),
        None => count.words(),
    };
    Some(Progress {
        marks,
        text,
        tasks,
        work: None,
        current: at,
        under_way: c.phase.under_way(),
        lists: matches!(c.phase, Phase::Blocked | Phase::OffTrack),
    })
}

/// How many of the parts are done. Without parts, the steps are counted.
pub(super) struct Count<'a> {
    /// The parts are counted.
    parts: bool,
    /// How many are done.
    pub(super) done: usize,
    /// How many there are.
    pub(super) all: usize,
    /// What one is called.
    pub(super) unit: &'a str,
}

impl<'a> Count<'a> {
    /// Counts them.
    fn of(job: &'a Job, lines: &[Line<'_>]) -> Self {
        let parts = lines.iter().any(|line| line.part.is_some());
        let counted = lines.iter().filter(|line| line.part.is_some() == parts);
        let states: Vec<TaskStatus> = counted.map(|line| line.status(None)).collect();
        let done = |status: &&TaskStatus| **status == TaskStatus::Done;
        Self {
            parts,
            done: states.iter().filter(done).count(),
            all: states.len(),
            unit: if parts { job.part_name() } else { "step" },
        }
    }

    /// "6 pictures done", or "4 of 6 pictures done".
    pub(super) fn words(&self) -> String {
        let all = plural(self.all, self.unit);
        if self.done == self.all {
            format!("{all} done")
        } else {
            format!("{} of {all} done", self.done)
        }
    }
}

/// How much of its work is done, for the lines that sum a session up: the parts for a team, else the tasks.
pub(super) fn count(c: &Conversation) -> Option<Count<'_>> {
    let frame = c.frame.as_ref().filter(|frame| !frame.tasks.is_empty())?;
    if let Some(job) = c.lent() {
        return Some(Count::of(job, &Line::all(job, frame)));
    }
    // The parts of a plan that waits for its team are not tasks, and none is started: the plan shows them.
    c.flow.is_empty().then(|| Count {
        parts: false,
        done: frame.count(TaskStatus::Done),
        all: frame.tasks.len(),
        unit: if c.is_work() { "step" } else { "task" },
    })
}

/// The result of a team, for the user to keep or to send parts of it back.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Board<'a> {
    /// What there is.
    pub heading: String,
    /// Why the team stopped there, "" at its end.
    pub asks: &'a str,
    /// What can be sent back. A single piece without an id for a work in one piece.
    pub pieces: Vec<Piece<'a>>,
    /// All of them are pictures.
    pub pictures: bool,
    /// The picture they were all made from.
    pub reference: Option<Sight<'a>>,
    /// What a piece is called, "" for a work in one piece.
    pub unit: &'a str,
    /// What happens once the pieces that were sent back are done, "" for nothing.
    pub then: String,
    /// What pressing yes says.
    pub keep: &'static str,
}

/// A piece of the result.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Piece<'a> {
    /// The part, "" for a work in one piece.
    pub id: &'a str,
    /// Its name.
    pub title: &'a str,
    /// What was last said of it, and by whom.
    pub note: String,
    /// It was proved.
    pub done: bool,
    /// The file to look at.
    pub shows: Option<Sight<'a>>,
}

impl<'a> Board<'a> {
    /// Reads it from a conversation, when its result waits for the user.
    pub fn of(c: &'a Conversation) -> Option<Self> {
        let (job, frame) = (c.lent().filter(|_| c.to_decide())?, c.frame.as_ref()?);
        let lines = Line::all(job, frame);
        let count = Count::of(job, &lines);
        let heading = match (count.parts, count.done == count.all) {
            (false, _) => "The result".into(),
            (true, true) => plural(count.all, count.unit),
            (true, false) => count.words(),
        };
        let pieces = if count.parts {
            Piece::each(c, job, &lines)
        } else {
            vec![Piece::whole(c, job, frame)]
        };
        let once = lines.iter().filter(|line| line.part.is_none());
        let once: Vec<&Task> = once.flat_map(|line| line.steps.iter().copied()).collect();
        let (after, before): (Vec<&Task>, Vec<&Task>) =
            once.into_iter().partition(|step| looks_at_parts(job, step));
        let mut made = before.iter().rev().filter_map(|step| job.shown(&step.id));
        let stuck = c.report.as_ref().filter(|_| c.phase == Phase::Blocked);
        let mine = |step: &str| frame.task(step).is_some_and(|task| task.who == ME);
        let approves = c.awaited().is_some_and(|(step, _)| mine(&step));
        Some(Self {
            heading: heading + ", for you to decide",
            asks: stuck.map_or("", |report| &report.question),
            pictures: pieces.iter().all(Piece::is_picture),
            pieces,
            reference: made.find(|path| handed::is_picture(path)).map(Sight::at),
            unit: if count.parts { count.unit } else { "" },
            then: again(job, &after),
            keep: match c.phase {
                Phase::OffTrack => "Keep it as it is",
                Phase::Blocked if !approves => "Go on as it is",
                _ => "All good",
            },
        })
    }
}

impl<'a> Piece<'a> {
    /// A piece for each part.
    fn each(c: &Conversation, job: &'a Job, lines: &[Line<'a>]) -> Vec<Self> {
        let piece = |line: &Line<'a>| {
            let part = line.part?;
            Some(Self {
                id: &part.id,
                title: &part.title,
                note: said(job, &line.steps),
                done: line.status(None) == TaskStatus::Done,
                shows: line.shows(c, job),
            })
        };
        lines.iter().filter_map(piece).collect()
    }

    /// The whole work, when it is in one piece.
    fn whole(c: &'a Conversation, job: &'a Job, frame: &'a Frame) -> Self {
        let all = Line {
            part: None,
            steps: frame.tasks.iter().collect(),
        };
        Self {
            id: "",
            title: &c.title,
            note: said(job, &all.steps),
            done: frame.all_settled(),
            shows: all.shows(c, job),
        }
    }

    /// It is seen at once.
    fn is_picture(&self) -> bool {
        self.shows.is_some_and(|sight| sight.picture)
    }
}

/// What an agent last said at these steps, with its name.
fn said(job: &Job, steps: &[&Task]) -> String {
    let own = |id: &str| steps.iter().any(|step| step.id == id);
    let mut passes = job.trail.iter();
    let last = passes.rfind(|pass| pass.who != ME && own(&pass.step));
    last.map_or_else(String::new, |pass| {
        format!("{}: {}", job.name_of(&pass.who), pass.note)
    })
}

/// Whether a step comes after the parts.
fn looks_at_parts(job: &Job, step: &Task) -> bool {
    let before = job.graph.as_ref().map(|graph| graph.before(&step.id));
    let part = |id: &String| !job.part_of(id).is_empty();
    before.is_some_and(|before| before.iter().any(part))
}

/// What happens at these steps once a part was done again: "" when nobody but the user looks at them all.
fn again(job: &Job, after: &[&Task]) -> String {
    let agents = after.iter().filter(|step| job.agent(&step.who).is_some());
    let names: BTreeSet<&str> = agents.map(|step| job.name_of(&step.who)).collect();
    let names: Vec<&str> = names.into_iter().collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => format!("{one} goes over the whole again"),
        all => format!("{} go over the whole again", all.join(" and ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::Ending;
    use crate::factory::lent::Redo;
    use crate::factory::team::Team;
    use crate::report::{ItemResult, ItemStatus};
    use crate::view::entry::Entry;

    /// A session that a workflow that is ready works for, with these parts, each with those it comes after.
    fn lent(flow: &str, parts: &[(&str, &[&str])]) -> Conversation {
        let mut team = Team::default();
        let id = team.add_ready(flow, 0.0).unwrap();
        let mut c = Conversation::new("c".into(), None, 0.0);
        c.begin_plan(Some(&id), Some("a story".into()), 1.0)
            .unwrap();
        assert!(count(&c).is_none(), "nothing to count before the plan");
        let part = |(id, after): &(&str, &[&str])| Task {
            id: (*id).into(),
            title: format!("The {id}"),
            after: after.iter().map(|id| (*id).into()).collect(),
            ..Task::default()
        };
        let frame = Frame {
            goal: "a story".into(),
            tasks: parts.iter().map(part).collect(),
            ..Frame::default()
        };
        c.propose(frame, 2.0);
        assert!(count(&c).is_none(), "nothing is started");
        c.lend(team.flow(&id).unwrap(), &team.agents, 3.0).unwrap();
        c
    }

    /// Ends the next step this way, with a file of this kind.
    fn step(c: &mut Conversation, status: ItemStatus, kind: &str) {
        let frame = c.frame.as_mut().unwrap();
        let task = frame.next_task().unwrap().clone();
        let summary = format!("said of {}", task.id);
        let done = frame.task_mut(&task.id).unwrap();
        done.status = status.of_task();
        done.summary.clone_from(&summary);
        c.seat(&task.who, 4.0);
        let ended = ItemResult {
            status,
            summary,
            shows: format!("{}.{kind}", task.id),
            question: "Which one?".into(),
            ..ItemResult::default()
        };
        c.hand_on(&task.id, &ended, 5.0);
    }

    fn text(c: &Conversation) -> String {
        progress(c).unwrap().text
    }

    fn finish(c: &mut Conversation) {
        while c.frame.as_ref().unwrap().next_task().is_some() {
            step(c, ItemStatus::Done, "md");
        }
        let judged = Ending::Judged {
            passed: true,
            evidence: String::new(),
            removed: None,
        };
        c.end_work(judged, &[], 9.0);
    }

    #[test]
    fn a_part_is_one_line_with_everyone_it_goes_through() {
        let mut c = lent("long-text", &[("fog", &[]), ("boat", &["fog"])]);
        assert_eq!(count(&c).unwrap().words(), "0 of 2 chapters done");
        assert_eq!(progress(&c).unwrap().tasks.len(), 2);
        c.begin_work(4.0);
        assert_eq!(text(&c), "Tess", "the bible is not a chapter");
        step(&mut c, ItemStatus::Done, "md");
        assert_eq!(text(&c), "Chapter 1 of 2 · Tess");
        step(&mut c, ItemStatus::Done, "md");
        step(&mut c, ItemStatus::Refused, "md");
        let seen = progress(&c).unwrap();
        let titles = seen.tasks.iter().map(|task| task.task.title.as_str());
        let titles: Vec<&str> = titles.collect();
        assert_eq!(titles[1..3], ["The fog", "The boat"]);
        assert_eq!((seen.tasks.len(), seen.tasks[1].back), (4, 1));
        assert_eq!(seen.tasks[1].hands.len(), 2);
        assert_eq!(seen.marks[..2], [Mark::Done, Mark::Now]);
        step(&mut c, ItemStatus::Done, "md");
        step(&mut c, ItemStatus::Done, "md");
        let seen = progress(&c).unwrap();
        let fog = &seen.tasks[1];
        assert_eq!(fog.shows.unwrap().path, "s2.fog.md", "what the writer made");
        assert_eq!(
            fog.task.summary, "said of s2.fog",
            "not what the reader said"
        );
        assert_eq!(count(&c).unwrap().words(), "1 of 2 chapters done");
        assert_eq!(
            Entry::of(&c, false).count,
            "1/2",
            "its parts, not the steps"
        );
    }

    #[test]
    fn what_waits_for_a_part_that_is_stuck_names_it() {
        let mut c = lent("long-text", &[("fog", &[]), ("boat", &["fog"])]);
        c.begin_work(4.0);
        step(&mut c, ItemStatus::Done, "md");
        step(&mut c, ItemStatus::Blocked, "md");
        let seen = progress(&c).unwrap();
        let states: Vec<_> = seen.tasks.iter().map(|task| task.task.status).collect();
        assert_eq!(states[1..3], [TaskStatus::Blocked, TaskStatus::Todo]);
        assert_eq!((seen.tasks[1].after, seen.tasks[2].after), ("", "The fog"));
    }

    #[test]
    fn the_board_shows_each_part_and_says_what_comes_after() {
        let mut c = lent("long-text", &[("fog", &[]), ("boat", &["fog"])]);
        c.begin_work(4.0);
        assert!(Board::of(&c).is_none(), "nothing to decide yet");
        finish(&mut c);
        let board = Board::of(&c).unwrap();
        assert_eq!(board.heading, "2 chapters, for you to decide");
        assert_eq!((board.unit, board.keep), ("chapter", "All good"));
        assert_eq!(board.then, "Owen goes over the whole again");
        assert!(!board.pictures && board.reference.is_none() && board.asks.is_empty());
        let boat = &board.pieces[1];
        assert_eq!((boat.id, boat.title, boat.done), ("boat", "The boat", true));
        assert_eq!(boat.note, "Owen: said of s3.boat");
        let again = |part: &str| Redo {
            part: part.into(),
            why: String::new(),
        };
        c.redo(&[again("boat")], 10.0).unwrap();
        assert!(Board::of(&c).is_none(), "it is being done again");
        finish(&mut c);
        c.agree(11.0).unwrap();
        assert!(Board::of(&c).is_none(), "they agreed");
    }

    #[test]
    fn pictures_are_shown_beside_the_one_they_come_from() {
        let mut c = lent("image-series", &[("fog", &[]), ("boat", &[])]);
        c.begin_work(4.0);
        step(&mut c, ItemStatus::Done, "png");
        c.call("s2");
        c.end_work(Ending::Blocked, &[], 5.0);
        assert!(Board::of(&c).is_none(), "no picture of the series yet");
        c.hear("Approve", 6.0).unwrap();
        c.begin_work(7.0);
        while c.frame.as_ref().unwrap().next_task().is_some() {
            step(&mut c, ItemStatus::Done, "png");
        }
        finish(&mut c);
        let board = Board::of(&c).unwrap();
        assert!(board.pictures);
        assert_eq!(board.reference.unwrap().path, "s1.png");
        assert_eq!(board.then, "", "nobody looks at them all but the user");
    }

    #[test]
    fn a_work_in_one_piece_has_one_piece_to_look_at() {
        let mut c = lent("quick-fix", &[]);
        assert!(progress(&c).is_none() && count(&c).is_none());
        c.begin_work(4.0);
        assert_eq!(text(&c), "Step 1 of 2 · Sam");
        finish(&mut c);
        let board = Board::of(&c).unwrap();
        assert_eq!(board.heading, "The result, for you to decide");
        assert_eq!((board.unit, board.pieces.len()), ("", 1));
        assert_eq!((board.pieces[0].id, board.pieces[0].title), ("", "a story"));
        assert!(board.pieces[0].shows.is_some());
    }
}
