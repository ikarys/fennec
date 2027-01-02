//! The main screen: tasks by project, and the works that have none.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::Serialize;

use crate::conversation::{Conversation, Phase};
use crate::factory::backlog::{Backlog, Todo};
use crate::factory::team::Team;
use crate::text::plural;
use crate::view::entry::{NO_FOLDER, Project};
use crate::view::factory::row::{
    Act, OVER, Place, Row, ended, planned, queued, row, running, waiting,
};
use crate::view::factory::{Calendar, sessions_fill};
use crate::view::standing::{Bucket, Sign, Standing, Tone};

/// A group of lines: a project, what agents do on their own, or what is done.
#[derive(Debug, PartialEq, Serialize)]
pub struct Shelf {
    /// Its key: a project folder, "own", or "done".
    pub key: String,
    /// Its name.
    pub name: String,
    /// Something in it calls the user.
    pub calls: bool,
    /// How much of it needs the user, in a few words.
    pub sum: String,
    /// It starts folded.
    pub folded: bool,
    /// One line each.
    pub lines: Vec<Line>,
}

/// One task, or one work without a task.
#[derive(Debug, PartialEq, Serialize)]
pub struct Line {
    /// The row it is drawn from.
    #[serde(flatten)]
    pub row: Row,
    /// The task it is, "" for a work without one.
    pub task: String,
    /// The note of the task, "" for none.
    pub note: String,
    /// It is done.
    pub done: bool,
    /// It calls the user.
    pub calls: bool,
    /// It is a session of the user: it opens with the others.
    pub session: bool,
}

/// The page of a task.
#[derive(Debug, PartialEq, Serialize)]
pub struct Sheet<'a> {
    /// The task.
    pub id: &'a str,
    /// Its title.
    pub title: &'a str,
    /// Its note.
    pub note: &'a str,
    /// Its project folder.
    pub folder: &'a str,
    /// It can be given to someone, or go to another project.
    pub movable: bool,
    /// It is ticked done.
    pub done: bool,
    /// Its line on the board.
    pub line: Line,
}

/// Where a task stands. The order is the one of the screen.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Stand {
    /// It waits for the user.
    You,
    /// It finished, to be ticked.
    Ended,
    /// Somebody is on it.
    Now,
    /// It is in line.
    Next,
    /// It is in a session with the user.
    Session,
    /// It has not been given yet.
    Todo,
    /// It is done.
    Done,
}

impl Stand {
    /// Reads it from a task and its conversation, if any.
    pub fn of(todo: Option<&Todo>, c: Option<&Conversation>) -> Self {
        if todo.is_some_and(Todo::is_done) {
            return Self::Done;
        }
        let Some(c) = c else {
            return Self::Todo;
        };
        match Place::of(c) {
            Place::You => Self::You,
            Place::Now => Self::Now,
            Place::Next => Self::Next,
            Place::Over if !c.is_work() => Self::Session,
            Place::Over if todo.is_none() => Self::Done,
            Place::Over if Standing::of(c).bucket == Bucket::Finished => Self::Ended,
            // Discarded, or stopped with nothing to decide.
            Place::Over => Self::Todo,
        }
    }

    /// Whether the user is expected: to decide, to answer, or to tick.
    fn calls(self) -> bool {
        matches!(self, Self::You | Self::Ended)
    }
}

/// Whether a conversation waits for the user, or for them to tick the task it was given.
pub(super) fn waits(backlog: &Backlog, c: &Conversation) -> bool {
    let mut open = backlog.todos.iter().filter(|todo| todo.link == c.id);
    Place::of(c) == Place::You || open.any(|todo| Stand::of(Some(todo), Some(c)).calls())
}

/// Whether a task can be given to someone: nobody is on it, and nothing in it waits for the user.
pub fn free(todo: &Todo, c: Option<&Conversation>) -> bool {
    matches!(
        Stand::of(Some(todo), c),
        Stand::Ended | Stand::Session | Stand::Todo
    )
}

/// What a line needs to know of the whole factory.
pub(super) struct Floor<'a> {
    /// The team.
    pub(super) team: &'a Team,
    /// Every conversation.
    all: &'a [Conversation],
    /// The works in line, the first to start first.
    line: Vec<&'a Conversation>,
    /// The sessions of the user take every place.
    held: bool,
}

impl<'a> Floor<'a> {
    /// Looks at the whole factory.
    pub fn of(team: &'a Team, all: &'a [Conversation]) -> Self {
        let next = |c: &&Conversation| c.is_work() && Place::of(c) == Place::Next;
        let mut line: Vec<&Conversation> = all.iter().filter(next).collect();
        line.sort_by(|a, b| a.queued_at.total_cmp(&b.queued_at));
        Self {
            team,
            all,
            line,
            held: sessions_fill(team, all),
        }
    }

    /// Why a work that was just given does not start yet, and what goes before it. "" when it starts.
    pub fn delay(&self, id: &str) -> String {
        let Some(c) = self.line.iter().find(|c| c.id == id) else {
            return String::new();
        };
        let held = self.team.holds(c);
        if !held.is_empty() {
            return held;
        }
        if self.held {
            return "Your sessions go first".into();
        }
        let now = self.all.iter().filter(|c| c.phase == Phase::Working);
        // One that is held lets the others pass.
        let line = self.line.iter().copied();
        let first = line
            .take_while(|c| c.id != id)
            .filter(|c| self.team.holds(c).is_empty());
        let ahead: Vec<&Conversation> = now.chain(first).collect();
        if ahead.len() < self.team.at_once() {
            return String::new();
        }
        match ahead.as_slice() {
            [one] => format!("In line, after \"{}\"", one.title),
            [.., last] => format!(
                "In line, {} before it, the last one \"{}\"",
                plural(ahead.len(), "work"),
                last.title
            ),
            [] => String::new(),
        }
    }

    /// The conversation a task was given to, `None` when there is none any more.
    fn given(&self, todo: &Todo) -> Option<&'a Conversation> {
        self.all.iter().find(|c| c.id == todo.link)
    }

    /// The page of a task.
    pub fn sheet<'t>(&self, todo: &'t Todo) -> Sheet<'t> {
        let c = self.given(todo);
        let (_, mut line) = self.line(Some(todo), c);
        line.row.project.clear();
        Sheet {
            id: &todo.id,
            title: &todo.title,
            note: &todo.note,
            folder: &todo.project,
            movable: free(todo, c),
            done: todo.is_done(),
            line,
        }
    }

    /// Everything there is to show: each task with its conversation, then the works without an open task. What is done and
    /// was put out of sight is not there.
    pub fn shown<'t>(
        &'t self,
        backlog: &'t Backlog,
    ) -> impl Iterator<Item = (Option<&'t Todo>, Option<&'t Conversation>)> {
        let tasks = backlog.todos.iter();
        let tasks = tasks.map(|todo| (Some(todo), self.given(todo)));
        let works = self.all.iter();
        let works = works.filter(|c| c.is_work() && !covered(backlog, c));
        let all = tasks.chain(works.map(|c| (None, Some(c))));
        all.filter(|(todo, c)| {
            let at = todo.map_or_else(|| c.map_or(0.0, |c| c.updated), |todo| todo.done);
            Stand::of(*todo, *c) != Stand::Done || !backlog.is_cleared(&home(*todo, *c).key, at)
        })
    }

    /// The board: one line per task, and one per work without an open task.
    pub fn shelves(
        &self,
        backlog: &Backlog,
        calendar: &Calendar,
        folders: &[Project],
    ) -> Vec<Shelf> {
        let (mut projects, mut own, mut done) = (BTreeMap::new(), Vec::new(), Vec::new());
        for (todo, c) in self.shown(backlog) {
            let (stand, mut line) = self.line(todo, c);
            let woke = c.is_some_and(|c| c.job.as_ref().is_some_and(|job| job.woke));
            if stand == Stand::Done {
                done.push((stand, line));
            } else if todo.is_none() && woke {
                own.push((stand, line));
            } else {
                line.row.project.clear();
                let project = home(todo, c);
                let place = folders.iter().position(|one| one.key == project.key);
                let last = project.key == NO_FOLDER;
                let rank = (last, place.unwrap_or(folders.len()), project.key.clone());
                let shelf = projects.entry(rank).or_insert((project, Vec::new()));
                shelf.1.push((stand, line));
            }
        }
        let wakes = self.team.agents.iter();
        let wakes = wakes.filter_map(|agent| planned(agent, calendar));
        let wakes: Vec<Line> = wakes.map(Line::from).collect();
        let shelves = projects.into_values();
        let mut shelves: Vec<Shelf> = shelves
            .map(|(project, lines)| self.shelf(&project.key, &project.label, lines, Vec::new()))
            .collect();
        shelves.push(self.shelf("own", "On their own", own, wakes));
        shelves.sort_by_key(|shelf| !shelf.calls);
        let mut done = self.shelf("done", "Done", done, Vec::new());
        done.lines.truncate(OVER);
        shelves.push(Shelf {
            sum: done.lines.len().to_string(),
            folded: true,
            ..done
        });
        shelves.retain(|shelf| !shelf.lines.is_empty());
        shelves
    }

    /// Lines in the order of the screen, with the wake-ups to come after them.
    fn shelf(
        &self,
        key: &str,
        name: &str,
        mut lines: Vec<(Stand, Line)>,
        wakes: Vec<Line>,
    ) -> Shelf {
        lines.sort_by(|(stand, a), (other, b)| self.order((*stand, a), (*other, b)));
        let calls = lines.iter().filter(|(_, line)| line.calls).count();
        let left = lines.iter().filter(|(stand, _)| *stand == Stand::Todo);
        let counts = [
            (calls, "for you"),
            (left.count(), "to do"),
            (wakes.len(), "planned"),
        ];
        let sum = counts.iter().filter(|(count, _)| *count > 0);
        let sum: Vec<String> = sum.map(|(count, what)| format!("{count} {what}")).collect();
        Shelf {
            key: key.into(),
            name: name.into(),
            calls: calls > 0,
            sum: sum.join(", "),
            folded: false,
            lines: lines
                .into_iter()
                .map(|(_, line)| line)
                .chain(wakes)
                .collect(),
        }
    }

    /// Which of two lines comes first on the screen.
    pub fn order(&self, (stand, a): (Stand, &Line), (other, b): (Stand, &Line)) -> Ordering {
        let within = match stand {
            Stand::Next => self.turn(&a.row.id).cmp(&self.turn(&b.row.id)),
            // As they were written.
            Stand::Todo => Ordering::Equal,
            _ => b.row.at.total_cmp(&a.row.at),
        };
        stand.cmp(&other).then(within)
    }

    /// The place of a work among all those in line.
    fn turn(&self, id: &str) -> usize {
        self.line.iter().position(|c| c.id == id).unwrap_or(0)
    }

    /// The line of a task, or of a work without one, and where it stands.
    pub fn line(&self, todo: Option<&Todo>, c: Option<&Conversation>) -> (Stand, Line) {
        let stand = Stand::of(todo, c);
        let mut row = match (stand, c) {
            (Stand::You, Some(c)) => waiting(c),
            (Stand::Now, Some(c)) => running(c),
            (Stand::Next, Some(c)) if c.is_work() => {
                queued(c, self.turn(&c.id), self.team, self.held)
            }
            (Stand::Next, Some(c)) => Row {
                sign: Some(Sign::Wait),
                can: Vec::new(),
                ..running(c)
            },
            (Stand::Ended, Some(c)) => quiet(c, Sign::Done, "Finished: tick it"),
            (Stand::Session, Some(c)) => quiet(c, Sign::Talk, "In a session"),
            (Stand::Done, Some(c)) if todo.is_none() => ended(c),
            _ => Row {
                project: todo
                    .filter(|todo| !todo.project.is_empty())
                    .map(|todo| Project::of(Some(&todo.project)).label)
                    .unwrap_or_default(),
                label: if stand == Stand::Done {
                    "Done"
                } else {
                    "To do"
                }
                .into(),
                at: todo.map_or(0.0, |todo| todo.done),
                ..Row::default()
            },
        };
        match c.filter(|c| c.is_work()) {
            // Setting aside drops its changes: a session has its own page for that.
            None => row.can.retain(|act| *act != Act::Aside),
            Some(_) if stand == Stand::Now => row.label = format!("{} works", row.face.name),
            Some(_) if ["Next", "In line"].contains(&row.label.as_str()) => {
                let who = if row.flow.is_empty() {
                    &row.face.name
                } else {
                    &row.flow
                };
                row.label = format!("{}, {who}", row.label);
            }
            Some(_) => {}
        }
        if let Some(todo) = todo {
            row.title.clone_from(&todo.title);
            row.can.extend_from_slice(match stand {
                Stand::Ended | Stand::Session => &[Act::Give, Act::Edit],
                Stand::You | Stand::Now | Stand::Next => &[Act::Edit],
                Stand::Todo => &[Act::Give, Act::Drop],
                Stand::Done => &[Act::Drop],
            });
        }
        let line = Line {
            task: todo.map(|todo| todo.id.clone()).unwrap_or_default(),
            note: todo.map(|todo| todo.note.clone()).unwrap_or_default(),
            done: todo.is_some_and(Todo::is_done),
            calls: stand.calls(),
            session: c.is_some_and(|c| !c.is_work()),
            ..Line::from(row)
        };
        (stand, line)
    }
}

impl From<Row> for Line {
    /// The line of what has no task.
    fn from(row: Row) -> Self {
        Self {
            row,
            task: String::new(),
            note: String::new(),
            done: false,
            calls: false,
            session: false,
        }
    }
}

/// The project of a task, else the one of its work.
pub(super) fn home(todo: Option<&Todo>, c: Option<&Conversation>) -> Project {
    Project::of(todo.map_or_else(
        || c.and_then(|c| c.source.as_deref()),
        |todo| Some(todo.project.as_str()).filter(|folder| !folder.is_empty()),
    ))
}

/// Whether a work already shows through a task. One that is done hides nothing that runs or waits.
fn covered(backlog: &Backlog, c: &Conversation) -> bool {
    let mut given = backlog.todos.iter().filter(|todo| todo.link == c.id);
    given.any(|todo| !todo.is_done() || Place::of(c) == Place::Over)
}

/// One that asks for nothing more than a look.
fn quiet(c: &Conversation, sign: Sign, label: &str) -> Row {
    Row {
        sign: Some(sign),
        tone: Some(Tone::Calm),
        label: label.into(),
        at: c.updated,
        ..row(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{Ending, Role};
    use crate::factory::job::Job;

    /// A ready team.
    fn team() -> Team {
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        team
    }

    #[test]
    fn a_work_given_while_others_run_says_what_goes_before_it() {
        let mut team = team();
        let work = |id: &str, phase, queued_at| {
            let mut c = enlist(id, alone_job(&team, 0));
            (c.title, c.phase, c.queued_at) = (format!("Title {id}"), phase, queued_at);
            c
        };
        let all = [
            work("a", Phase::Working, 1.0),
            work("c", Phase::Queued, 3.0),
            work("b", Phase::Queued, 2.0),
        ];
        let delay = |team: &Team, id: &str| Floor::of(team, &all).delay(id);
        team.allow(1).unwrap();
        assert_eq!(delay(&team, "a"), "", "it runs");
        assert_eq!(delay(&team, "b"), "In line, after \"Title a\"");
        assert_eq!(
            delay(&team, "c"),
            "In line, 2 works before it, the last one \"Title b\""
        );
        team.allow(2).unwrap();
        assert_eq!(delay(&team, "b"), "", "there is a place for it");
        assert!(delay(&team, "c").starts_with("In line, 2 works"));
        team.halted = true;
        assert_eq!(delay(&team, "b"), "The factory is paused");
    }

    /// Writes a task in a backlog.
    fn add(backlog: &mut Backlog, text: &str, project: &str) -> String {
        backlog.add(text, project, 0.0).unwrap()
    }

    /// Gives a task to a conversation.
    fn link(backlog: &mut Backlog, id: &str, to: &str) {
        backlog.link(id, to).unwrap();
    }

    /// A work of the factory, in line.
    fn enlist(id: &str, job: Job) -> Conversation {
        let mut c = Conversation::new(id.into(), Some("/p/shop".into()), 0.0);
        c.enlist(job, Role::User, "do it", "work".into(), 1.0);
        c
    }

    /// A work alone with one agent.
    fn alone_job(team: &Team, at: usize) -> Job {
        Job::alone(&team.agents[at], false)
    }

    /// A work through the Quick fix workflow.
    fn flow_job(team: &Team) -> Job {
        Job::through(&team.flows[1], &team.agents)
    }

    /// A work Sam is on.
    fn running(team: &Team, id: &str) -> Conversation {
        let mut c = enlist(id, alone_job(team, 2));
        c.begin_work(2.0);
        c
    }

    /// A work that waits for the user.
    fn waiting(team: &Team, id: &str) -> Conversation {
        let mut c = running(team, id);
        c.end_work(Ending::Blocked, &[], 3.0);
        c
    }

    /// A work that finished.
    fn finished(team: &Team, id: &str) -> Conversation {
        let mut c = running(team, id);
        c.end_work(
            Ending::Judged {
                passed: true,
                evidence: String::new(),
                removed: None,
            },
            &[],
            3.0,
        );
        c
    }

    /// A work that was discarded.
    fn discarded(team: &Team, id: &str) -> Conversation {
        let mut c = finished(team, id);
        c.discarded(None, 3.0);
        c
    }

    /// A work that was stopped.
    fn stopped(team: &Team, id: &str) -> Conversation {
        let mut c = running(team, id);
        c.end_work(Ending::Stopped, &[], 3.0);
        c
    }

    /// A work in line through Quick fix.
    fn queued_work(team: &Team, id: &str) -> Conversation {
        enlist(id, flow_job(team))
    }

    /// A session of the user.
    fn session(id: &str) -> Conversation {
        let mut c = Conversation::new(id.into(), Some("/p/shop".into()), 0.0);
        c.phase = Phase::Chat;
        c
    }

    /// A task, with a link and a done date.
    fn todo(link: &str, done: f64) -> Todo {
        Todo {
            id: "t1".into(),
            title: "Task".into(),
            note: String::new(),
            project: String::new(),
            link: link.into(),
            made: 0.0,
            done,
        }
    }

    /// The shelves for a team, backlog and conversations.
    fn shelves_for(team: &Team, backlog: &Backlog, all: &[Conversation]) -> Vec<Shelf> {
        Floor::of(team, all).shelves(backlog, &Calendar::new(), &[])
    }

    /// The line of a task, among the shelves.
    fn line_for_task<'a>(shelves: &'a [Shelf], task: &str) -> &'a Line {
        shelves
            .iter()
            .flat_map(|shelf| shelf.lines.iter())
            .find(|line| line.task == task)
            .unwrap()
    }

    #[test]
    fn stand_of_each_moment() {
        let team = team();
        assert_eq!(Stand::of(Some(&todo("", 0.0)), None), Stand::Todo);
        assert_eq!(Stand::of(Some(&todo("gone", 0.0)), None), Stand::Todo);
        assert_eq!(
            Stand::of(Some(&todo("c", 0.0)), Some(&discarded(&team, "c"))),
            Stand::Todo
        );
        assert_eq!(
            Stand::of(Some(&todo("c", 0.0)), Some(&stopped(&team, "c"))),
            Stand::Todo
        );
        assert_eq!(
            Stand::of(Some(&todo("c", 0.0)), Some(&waiting(&team, "c"))),
            Stand::You
        );
        assert_eq!(
            Stand::of(Some(&todo("c", 0.0)), Some(&running(&team, "c"))),
            Stand::Now
        );
        assert_eq!(
            Stand::of(Some(&todo("c", 0.0)), Some(&queued_work(&team, "c"))),
            Stand::Next
        );
        assert_eq!(
            Stand::of(Some(&todo("c", 0.0)), Some(&session("c"))),
            Stand::Session
        );
        assert_eq!(
            Stand::of(Some(&todo("c", 0.0)), Some(&finished(&team, "c"))),
            Stand::Ended
        );
        assert_eq!(
            Stand::of(Some(&todo("c", 1.0)), Some(&running(&team, "c"))),
            Stand::Done
        );
        assert_eq!(Stand::of(None, Some(&finished(&team, "c"))), Stand::Done);
        assert_eq!(Stand::of(None, Some(&discarded(&team, "c"))), Stand::Done);
    }

    #[test]
    fn a_task_without_a_conversation_is_to_do() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        let shelves = shelves_for(&team, &backlog, &[]);
        let line = line_for_task(&shelves, &id);
        assert_eq!(line.row.label, "To do");
        assert_eq!((line.row.id.as_str(), line.row.opens), ("", false));
        assert_eq!(line.row.can, [Act::Give, Act::Drop]);
    }

    #[test]
    fn a_task_given_then_gone_is_to_do() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        link(&mut backlog, &id, "gone");
        let shelves = shelves_for(&team, &backlog, &[]);
        assert_eq!(line_for_task(&shelves, &id).row.label, "To do");
    }

    #[test]
    fn a_discarded_work_is_to_do() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        link(&mut backlog, &id, "c");
        let shelves = shelves_for(&team, &backlog, &[discarded(&team, "c")]);
        assert_eq!(line_for_task(&shelves, &id).row.label, "To do");
    }

    #[test]
    fn a_stopped_work_is_to_do() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        link(&mut backlog, &id, "c");
        let shelves = shelves_for(&team, &backlog, &[stopped(&team, "c")]);
        assert_eq!(line_for_task(&shelves, &id).row.label, "To do");
    }

    #[test]
    fn a_waiting_work_calls_the_user() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        link(&mut backlog, &id, "c");
        let shelves = shelves_for(&team, &backlog, &[waiting(&team, "c")]);
        let line = line_for_task(&shelves, &id);
        assert!(line.calls && line.row.can.contains(&Act::Edit));
    }

    #[test]
    fn a_running_work_says_who_works() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        link(&mut backlog, &id, "c");
        let shelves = shelves_for(&team, &backlog, &[running(&team, "c")]);
        let line = line_for_task(&shelves, &id);
        assert_eq!(line.row.label, "Sam works");
        assert_eq!(line.row.can, [Act::Stop, Act::Edit]);
    }

    #[test]
    fn a_work_in_line_says_who_it_goes_through() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        link(&mut backlog, &id, "c");
        let shelves = shelves_for(&team, &backlog, &[queued_work(&team, "c")]);
        let line = line_for_task(&shelves, &id);
        assert_eq!(line.row.label, "Next, Quick fix");
        assert!(line.row.can.contains(&Act::Edit));
    }

    #[test]
    fn a_session_says_it_is_in_a_session() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        link(&mut backlog, &id, "c");
        let shelves = shelves_for(&team, &backlog, &[session("c")]);
        let line = line_for_task(&shelves, &id);
        assert_eq!(line.row.label, "In a session");
        assert_eq!(line.row.can, [Act::Give, Act::Edit]);
    }

    #[test]
    fn a_finished_work_waits_to_be_ticked() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        link(&mut backlog, &id, "c");
        let shelves = shelves_for(&team, &backlog, &[finished(&team, "c")]);
        let line = line_for_task(&shelves, &id);
        assert_eq!(line.row.label, "Finished: tick it");
        assert!(line.calls);
        assert_eq!(line.row.can, [Act::Give, Act::Edit]);
        assert_eq!(shelves[0].sum, "1 for you");
        assert!(waits(&backlog, &finished(&team, "c")));
        backlog.tick(&id, true, 5.0).unwrap();
        assert!(!waits(&backlog, &finished(&team, "c")));
    }

    #[test]
    fn a_done_task_is_in_the_done_shelf() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        backlog.tick(&id, true, 5.0).unwrap();
        let shelves = shelves_for(&team, &backlog, &[]);
        let shelf = shelves.iter().find(|shelf| shelf.key == "done").unwrap();
        let line = &shelf.lines[0];
        assert_eq!(line.row.label, "Done");
        assert_eq!(line.row.at, 5.0);
        assert_eq!(line.row.can, [Act::Drop]);
        assert!(shelf.folded && !shelf.calls);
        assert_eq!(shelf.sum, "1");
    }

    #[test]
    fn a_done_task_never_hides_a_work_that_runs() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        link(&mut backlog, &id, "c");
        backlog.tick(&id, true, 5.0).unwrap();
        let shelves = shelves_for(&team, &backlog, &[running(&team, "c")]);
        let project = shelves.iter().find(|shelf| shelf.key == "/p/shop").unwrap();
        assert_eq!(project.lines.len(), 1);
        assert_eq!(
            (
                project.lines[0].task.as_str(),
                project.lines[0].row.label.as_str()
            ),
            ("", "Sam works")
        );
        let done = shelves.iter().find(|shelf| shelf.key == "done").unwrap();
        assert_eq!(done.lines.len(), 1);
        assert_eq!(done.lines[0].task, id);
    }

    #[test]
    fn shelves_and_lines_are_in_the_order_of_the_screen() {
        let team = team();
        let mut backlog = Backlog::default();
        let todo_id = add(&mut backlog, "To do", "/p/shop");
        let next_id = add(&mut backlog, "Next", "/p/shop");
        let now_id = add(&mut backlog, "Now", "/p/shop");
        let you_id = add(&mut backlog, "You", "/p/shop");
        let other_id = add(&mut backlog, "Other", "/p/other");
        let done_id = add(&mut backlog, "Done", "/p/shop");
        link(&mut backlog, &next_id, "next");
        link(&mut backlog, &now_id, "now");
        link(&mut backlog, &you_id, "you");
        backlog.tick(&done_id, true, 5.0).unwrap();
        let all = vec![
            waiting(&team, "you"),
            running(&team, "now"),
            queued_work(&team, "next"),
        ];
        let calendar = Calendar::from([(team.agents[1].id.clone(), "02:00".to_owned())]);
        let folders = vec![Project::of(Some("/p/other")), Project::of(Some("/p/shop"))];
        let shelves = Floor::of(&team, &all).shelves(&backlog, &calendar, &folders);
        let keys: Vec<&str> = shelves.iter().map(|shelf| shelf.key.as_str()).collect();
        assert_eq!(keys, ["/p/shop", "/p/other", "own", "done"]);
        let shop = &shelves[0];
        let order: Vec<&str> = shop.lines.iter().map(|line| line.task.as_str()).collect();
        assert_eq!(
            order,
            [
                you_id.as_str(),
                now_id.as_str(),
                next_id.as_str(),
                todo_id.as_str()
            ]
        );
        assert_eq!(shop.sum, "1 for you, 1 to do");
        assert!(shop.calls && !shop.folded);
        assert_eq!(shelves[1].lines[0].task, other_id);
        assert_eq!(shelves[2].sum, "1 planned");
        assert_eq!(shelves[3].sum, "1");
    }

    #[test]
    fn a_session_that_asks_calls_without_being_set_aside() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        link(&mut backlog, &id, "c");
        let mut c = session("c");
        c.phase = Phase::Blocked;
        let shelves = shelves_for(&team, &backlog, &[c]);
        let line = line_for_task(&shelves, &id);
        assert!(line.calls);
        assert_eq!(line.row.can, [Act::Edit]);
    }

    #[test]
    fn what_an_agent_woke_up_for_is_on_its_own_shelf() {
        let team = team();
        let woken = enlist("c", Job::alone(&team.agents[2], true));
        let shelves = shelves_for(&team, &Backlog::default(), &[woken]);
        assert_eq!((shelves.len(), shelves[0].key.as_str()), (1, "own"));
        let line = &shelves[0].lines[0];
        assert_eq!(
            (line.row.project.as_str(), line.row.label.as_str()),
            ("shop", "Next, Sam")
        );
    }

    #[test]
    fn free_is_only_for_what_can_be_given() {
        let team = team();
        assert!(free(&todo("", 0.0), None));
        assert!(free(&todo("c", 0.0), Some(&finished(&team, "c"))));
        assert!(free(&todo("c", 0.0), Some(&session("c"))));
        assert!(!free(&todo("c", 0.0), Some(&waiting(&team, "c"))));
        assert!(!free(&todo("c", 0.0), Some(&running(&team, "c"))));
        assert!(!free(&todo("c", 0.0), Some(&queued_work(&team, "c"))));
        assert!(!free(&todo("c", 1.0), None));
    }

    #[test]
    fn a_sheet_shows_its_line_without_a_project() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "/p/shop");
        let sheet = Floor::of(&team, &[]).sheet(backlog.todo(&id).unwrap());
        assert_eq!(sheet.line.row.project, "");
        assert!(sheet.movable && !sheet.done);
        assert_eq!(sheet.folder, "/p/shop");
    }
}
