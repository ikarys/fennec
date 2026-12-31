//! The board in columns: where a card is, from its work.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::conversation::Conversation;
use crate::factory::backlog::{Backlog, Column, Todo};
use crate::factory::team::Team;
use crate::view::canvas::Face;
use crate::view::entry::{NO_FOLDER, Project};
use crate::view::factory::board::{Floor, Line, Stand, home};
use crate::view::factory::row::{OVER, Place};
use crate::view::job::holder;
use crate::view::pick::Pick;

/// The key of the column of what is not given yet.
pub const TODO: &str = "todo";
/// The key of what somebody has, and no column of the user gathers.
pub const WAY: &str = "way";
/// The key of what waits for the user.
pub const YOU: &str = "you";
/// The key of what is done.
pub const DONE: &str = "done";

/// The board in columns.
#[derive(Debug, PartialEq, Serialize)]
pub struct Kanban {
    /// Its columns, in the order they are shown.
    pub columns: Vec<Pile>,
    /// Which project is shown: all of them, then each one that has a card.
    pub projects: Vec<Pick>,
}

/// One column.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Pile {
    /// Its key: a fixed one, or the id of a column the user added.
    pub key: String,
    /// Its name.
    pub name: String,
    /// Its agents, to draw them.
    pub takers: Vec<Face>,
    /// The ids of its takers, for one the user added.
    pub picks: Vec<String>,
    /// The user added it.
    pub own: bool,
    /// What is dropped there is given to someone to pick.
    pub asks: bool,
    /// One of its cards calls the user.
    pub calls: bool,
    /// What it says when it is empty.
    pub hint: String,
    /// Its cards.
    pub cards: Vec<Card>,
}

/// One card.
#[derive(Debug, PartialEq, Serialize)]
pub struct Card {
    /// The line it is drawn from.
    #[serde(flatten)]
    pub line: Line,
    /// The columns it can be dropped on.
    pub to: Vec<String>,
}

impl Kanban {
    /// The board in columns, for one project or "" for all of them.
    pub(super) fn of(floor: &Floor<'_>, backlog: &Backlog, only: &str) -> Self {
        let mut columns = piles(backlog, floor.team);
        let mut projects = BTreeMap::new();
        if !only.is_empty() {
            // It stays a choice, once it has no card any more.
            let folder = Some(only).filter(|key| *key != NO_FOLDER);
            projects.insert(only.to_owned(), Project::of(folder).label);
        }
        let mut lines = Vec::new();
        for (todo, c) in floor.shown(backlog) {
            let (stand, mut line) = floor.line(todo, c);
            let project = home(todo, c);
            line.row.project = if only.is_empty() && project.key != NO_FOLDER {
                project.label.clone()
            } else {
                String::new()
            };
            if only.is_empty() || project.key == only {
                let to = todo.map(|todo| targets(todo, c, backlog));
                let to = to.unwrap_or_default();
                lines.push((stand, place(stand, c, backlog), Card { line, to }));
            }
            projects.insert(project.key, project.label);
        }
        lines.sort_by(|(stand, _, a), (other, _, b)| {
            floor.order((*stand, &a.line), (*other, &b.line))
        });
        for pile in &mut columns {
            let own = lines.extract_if(.., |(_, key, _)| *key == pile.key);
            pile.cards = own.map(|(_, _, card)| card).collect();
            pile.calls = pile.cards.iter().any(|card| card.line.calls);
            if pile.key == DONE {
                pile.cards.truncate(OVER);
            }
        }
        let mut projects: Vec<(String, String)> = projects.into_iter().collect();
        projects.sort_by(|(_, a), (_, b)| a.cmp(b));
        let all = Pick::new("", "All projects", only.is_empty());
        let each = projects.into_iter().map(|(key, label)| {
            let on = key == only;
            Pick::new(key, label, on)
        });
        Self {
            columns,
            projects: std::iter::once(all).chain(each).collect(),
        }
    }
}

/// The columns, empty: the fixed ones around those the user added.
fn piles(backlog: &Backlog, team: &Team) -> Vec<Pile> {
    let fixed = |key: &str, name: &str, hint: &str| Pile {
        key: key.into(),
        name: name.into(),
        hint: hint.into(),
        ..Pile::default()
    };
    let way = if backlog.columns.is_empty() {
        "Under way"
    } else {
        "Others at work"
    };
    let mut columns = vec![fixed(TODO, "To do", "Nothing to do")];
    columns.extend(backlog.columns.iter().map(|column| user_pile(column, team)));
    columns.extend([
        Pile {
            asks: true,
            ..fixed(WAY, way, "Drop a task here to pick who takes it")
        },
        fixed(YOU, "For you", "Nothing waits for you"),
        fixed(DONE, "Done", "Drop a task here to tick it"),
    ]);
    columns
}

/// A column the user added, named for the takers that still exist.
fn user_pile(column: &Column, team: &Team) -> Pile {
    let mut takers = Vec::new();
    let mut picks = Vec::new();
    let mut names = Vec::new();
    for taker in &column.takers {
        if let Ok(agent) = team.agent(taker) {
            takers.push(Face::of(agent));
            picks.push(taker.clone());
            names.push(agent.name.clone());
        } else if let Ok(flow) = team.flow(taker) {
            picks.push(taker.clone());
            names.push(flow.name.clone());
        }
    }
    let name = if names.is_empty() {
        "Nobody left".into()
    } else {
        names.join(", ")
    };
    let hint = match names.as_slice() {
        [name] => format!("Drop a task here: {name} takes it"),
        [] => "Nobody takes what is dropped here".into(),
        _ => "Drop a task here: the first one free takes it".into(),
    };
    Pile {
        key: column.id.clone(),
        name,
        takers,
        picks,
        own: true,
        hint,
        ..Pile::default()
    }
}

/// The key of the column a card is in.
fn place(stand: Stand, c: Option<&Conversation>, backlog: &Backlog) -> String {
    let key = match stand {
        Stand::Todo => TODO,
        Stand::Done => DONE,
        Stand::You | Stand::Ended => YOU,
        Stand::Session | Stand::Now | Stand::Next => {
            let work = c.filter(|c| c.is_work());
            let work = work.and_then(|c| Some((holder(c).id, c.job.as_ref()?)));
            let has = |column: &&Column| {
                work.as_ref().is_some_and(|(who, job)| {
                    column.takers.iter().any(|id| id == who || *id == job.flow)
                })
            };
            let mine = backlog.columns.iter().find(has);
            mine.map_or(WAY, |column| column.id.as_str())
        }
    };
    key.to_owned()
}

/// The columns a task can be dropped on. The one where it already is does not count.
pub fn targets(todo: &Todo, c: Option<&Conversation>, backlog: &Backlog) -> Vec<String> {
    let stand = Stand::of(Some(todo), c);
    let mine = backlog.columns.iter().map(|column| column.id.as_str());
    let free = [TODO].into_iter().chain(mine);
    let to: Vec<&str> = match stand {
        Stand::Todo | Stand::Ended | Stand::Session => free.chain([WAY, DONE]).collect(),
        // In line, nobody began: it can still change hands.
        Stand::Next if c.is_some_and(|c| c.is_work()) => free.collect(),
        Stand::Done => vec![TODO],
        Stand::Next | Stand::Now | Stand::You => Vec::new(),
    };
    let here = place(stand, c, backlog);
    let to = to.into_iter().filter(|key| *key != here);
    to.map(str::to_owned).collect()
}

/// Who takes what is dropped on a column: of those who take work now, the one with the least to do.
pub fn first_free(takers: &[String], team: &Team, all: &[Conversation]) -> Option<String> {
    let takes = |id: &&String| {
        team.agent(id).is_ok_and(|agent| agent.on)
            || team
                .flow(id)
                .is_ok_and(|flow| !flow.graph.steps().is_empty())
    };
    let load = |id: &&String| {
        let under_way = |c: &&Conversation| matches!(Place::of(c), Place::Now | Place::Next);
        let has = |c: &&Conversation| {
            let job = c.job.as_ref().filter(|_| c.is_work());
            job.is_some_and(|job| holder(c).id == **id || job.flow == **id)
        };
        all.iter().filter(under_way).filter(has).count()
    };
    takers.iter().filter(takes).min_by_key(load).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{Ending, Phase, Role};
    use crate::factory::job::Job;

    /// A ready team.
    fn team() -> Team {
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        team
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

    /// A work of one agent, in line.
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

    /// A work in line through Quick fix.
    fn queued_work(team: &Team, id: &str) -> Conversation {
        enlist(id, flow_job(team))
    }

    /// A work in line with one agent.
    fn queued_alone(team: &Team, id: &str, at: usize) -> Conversation {
        enlist(id, alone_job(team, at))
    }

    /// A session of the user.
    fn session(id: &str) -> Conversation {
        let mut c = Conversation::new(id.into(), Some("/p/shop".into()), 0.0);
        c.phase = Phase::Chat;
        c
    }

    /// The board for a team, backlog and conversations, showing all projects.
    fn board(team: &Team, backlog: &Backlog, all: &[Conversation]) -> Kanban {
        Kanban::of(&Floor::of(team, all), backlog, "")
    }

    /// The pile with this key.
    fn pile<'a>(board: &'a Kanban, key: &str) -> &'a Pile {
        board.columns.iter().find(|pile| pile.key == key).unwrap()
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

    #[test]
    fn fixed_columns_alone() {
        let board = board(&team(), &Backlog::default(), &[]);
        let columns = board.columns.iter();
        let said: Vec<_> = columns
            .map(|pile| (pile.key.as_str(), pile.name.as_str(), pile.asks))
            .collect();
        assert_eq!(
            said,
            [
                (TODO, "To do", false),
                (WAY, "Under way", true),
                (YOU, "For you", false),
                (DONE, "Done", false)
            ]
        );
        assert!(board.columns.iter().all(|pile| !pile.own && !pile.calls));
        assert_eq!(board.projects, [Pick::new("", "All projects", true)]);
    }

    #[test]
    fn a_user_column_is_named_for_its_takers() {
        let team = team();
        let mut backlog = Backlog::default();
        let column = backlog
            .add_column(vec![team.agents[0].id.clone(), team.flows[1].id.clone()])
            .unwrap();
        let single = backlog.add_column(vec![team.agents[1].id.clone()]).unwrap();
        let board = board(&team, &backlog, &[]);
        assert_eq!(
            board
                .columns
                .iter()
                .map(|pile| pile.key.as_str())
                .collect::<Vec<_>>(),
            [TODO, column.as_str(), single.as_str(), WAY, YOU, DONE]
        );
        assert_eq!(pile(&board, WAY).name, "Others at work");
        let several = pile(&board, &column);
        assert_eq!(
            several.name,
            format!("{}, {}", team.agents[0].name, team.flows[1].name)
        );
        assert_eq!(several.takers.len(), 1);
        assert_eq!(
            several.picks,
            [team.agents[0].id.clone(), team.flows[1].id.clone()]
        );
        assert!(several.own && !several.asks);
        assert_eq!(
            several.hint,
            "Drop a task here: the first one free takes it"
        );
        let single_pile = pile(&board, &single);
        assert_eq!(single_pile.name, team.agents[1].name);
        assert_eq!(
            single_pile.hint,
            format!("Drop a task here: {} takes it", team.agents[1].name)
        );
    }

    #[test]
    fn a_column_whose_takers_left() {
        let team = team();
        let mut backlog = Backlog::default();
        let column = backlog
            .add_column(vec!["gone".into(), "also-gone".into()])
            .unwrap();
        let board = board(&team, &backlog, &[]);
        let pile = pile(&board, &column);
        assert_eq!(pile.name, "Nobody left");
        assert!(pile.takers.is_empty() && pile.picks.is_empty());
        assert_eq!(pile.hint, "Nobody takes what is dropped here");
    }

    #[test]
    fn a_work_in_line_through_a_workflow_goes_to_its_column() {
        let team = team();
        let mut backlog = Backlog::default();
        let column = backlog.add_column(vec![team.flows[1].id.clone()]).unwrap();
        let board = board(&team, &backlog, &[queued_work(&team, "c")]);
        assert_eq!(pile(&board, &column).cards.len(), 1);
        assert_eq!(pile(&board, WAY).cards.len(), 0);
        assert!(pile(&board, &column).cards[0].to.is_empty());
    }

    #[test]
    fn a_work_in_line_goes_to_the_agent_who_holds_it_or_way() {
        let team = team();
        let mut backlog = Backlog::default();
        let column = backlog.add_column(vec![team.agents[0].id.clone()]).unwrap();
        let board = board(&team, &backlog, &[queued_alone(&team, "c", 0)]);
        assert_eq!(pile(&board, &column).cards.len(), 1);
        let mut other = Backlog::default();
        let missed = other.add_column(vec![team.agents[4].id.clone()]).unwrap();
        let without = Kanban::of(
            &Floor::of(&team, &[queued_alone(&team, "c", 0)]),
            &other,
            "",
        );
        assert_eq!(pile(&without, &missed).cards.len(), 0);
        assert_eq!(pile(&without, WAY).cards.len(), 1);
    }

    #[test]
    fn a_session_is_in_way() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        link(&mut backlog, &id, "c");
        let board = board(&team, &backlog, &[session("c")]);
        assert_eq!(pile(&board, WAY).cards.len(), 1);
        assert_eq!(pile(&board, WAY).cards[0].line.row.label, "In a session");
    }

    #[test]
    fn a_finished_work_waits_in_you() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        link(&mut backlog, &id, "c");
        let board = board(&team, &backlog, &[finished(&team, "c")]);
        assert_eq!(pile(&board, YOU).cards.len(), 1);
        assert!(pile(&board, YOU).calls);
        assert!(pile(&board, YOU).cards[0].line.calls);
    }

    #[test]
    fn a_done_task_is_in_done() {
        let team = team();
        let mut backlog = Backlog::default();
        let id = add(&mut backlog, "Do it", "");
        backlog.tick(&id, true, 5.0).unwrap();
        let board = board(&team, &backlog, &[]);
        assert_eq!(pile(&board, DONE).cards.len(), 1);
    }

    #[test]
    fn targets_of_each_stand() {
        let team = team();
        let mut backlog = Backlog::default();
        let column = backlog.add_column(vec![team.agents[4].id.clone()]).unwrap();
        assert_eq!(
            targets(&todo("", 0.0), None, &backlog),
            [column.clone(), WAY.to_owned(), DONE.to_owned()]
        );
        assert_eq!(
            targets(&todo("c", 0.0), Some(&finished(&team, "c")), &backlog),
            [
                TODO.to_owned(),
                column.clone(),
                WAY.to_owned(),
                DONE.to_owned()
            ]
        );
        assert_eq!(
            targets(&todo("c", 0.0), Some(&session("c")), &backlog),
            [TODO.to_owned(), column.clone(), DONE.to_owned()]
        );
        assert_eq!(
            targets(
                &todo("c", 0.0),
                Some(&queued_alone(&team, "c", 0)),
                &backlog
            ),
            [TODO.to_owned(), column]
        );
        assert_eq!(targets(&todo("", 1.0), None, &backlog), [TODO.to_owned()]);
        let mut queued = Conversation::new("c".into(), Some("/p/shop".into()), 0.0);
        queued.phase = Phase::Queued;
        assert!(targets(&todo("c", 0.0), Some(&queued), &backlog).is_empty());
        assert!(targets(&todo("c", 0.0), Some(&running(&team, "c")), &backlog).is_empty());
        assert!(targets(&todo("c", 0.0), Some(&waiting(&team, "c")), &backlog).is_empty());
        let mut held = Backlog::default();
        held.add_column(vec![team.agents[0].id.clone()]).unwrap();
        assert_eq!(
            targets(&todo("c", 0.0), Some(&queued_alone(&team, "c", 0)), &held),
            [TODO.to_owned()]
        );
    }

    #[test]
    fn narrowing_to_a_project_keeps_only_its_cards() {
        let team = team();
        let mut backlog = Backlog::default();
        let shop = add(&mut backlog, "Shop", "/p/shop");
        add(&mut backlog, "Other", "/p/other");
        let all = board(&team, &backlog, &[]);
        assert_eq!(pile(&all, TODO).cards.len(), 2);
        assert_eq!(
            all.projects
                .iter()
                .map(|pick| pick.value.as_str())
                .collect::<Vec<_>>(),
            ["", "/p/other", "/p/shop"]
        );
        assert!(all.projects[0].on);
        let card = pile(&all, TODO)
            .cards
            .iter()
            .find(|card| card.line.task == shop)
            .unwrap();
        assert_eq!(card.line.row.project, "shop");
        let narrowed = Kanban::of(&Floor::of(&team, &[]), &backlog, "/p/shop");
        assert_eq!(pile(&narrowed, TODO).cards.len(), 1);
        let card = &pile(&narrowed, TODO).cards[0];
        assert_eq!(
            (card.line.task.as_str(), card.line.row.project.as_str()),
            (shop.as_str(), "")
        );
        assert_eq!(
            narrowed
                .projects
                .iter()
                .map(|pick| (pick.value.as_str(), pick.on))
                .collect::<Vec<_>>(),
            [("", false), ("/p/other", false), ("/p/shop", true)]
        );
        let mut only_other = Backlog::default();
        add(&mut only_other, "Other", "/p/other");
        let empty = Kanban::of(&Floor::of(&team, &[]), &only_other, "/p/shop");
        assert!(empty.columns.iter().all(|pile| pile.cards.is_empty()));
        assert_eq!(
            empty
                .projects
                .iter()
                .map(|pick| (pick.value.as_str(), pick.label.as_str(), pick.on))
                .collect::<Vec<_>>(),
            [
                ("", "All projects", false),
                ("/p/other", "other", false),
                ("/p/shop", "shop", true)
            ]
        );
    }

    #[test]
    fn first_free_skips_who_rests_prefers_who_has_less_and_none() {
        let mut resting = team();
        resting.agents[0].on = false;
        assert_eq!(
            first_free(
                &[resting.agents[0].id.clone(), resting.agents[1].id.clone()],
                &resting,
                &[]
            ),
            Some(resting.agents[1].id.clone())
        );
        assert_eq!(
            first_free(&[resting.agents[0].id.clone()], &resting, &[]),
            None
        );
        let team = team();
        let all = vec![running(&team, "c")];
        assert_eq!(
            first_free(
                &[team.agents[2].id.clone(), team.agents[0].id.clone()],
                &team,
                &all
            ),
            Some(team.agents[0].id.clone())
        );
        let all = vec![queued_work(&team, "c")];
        assert_eq!(
            first_free(
                &[team.flows[1].id.clone(), team.agents[0].id.clone()],
                &team,
                &all
            ),
            Some(team.agents[0].id.clone())
        );
        assert_eq!(
            first_free(
                &[team.agents[0].id.clone(), team.agents[1].id.clone()],
                &team,
                &[]
            ),
            Some(team.agents[0].id.clone())
        );
        assert_eq!(first_free(&[], &team, &[]), None);
        assert_eq!(first_free(&["gone".into()], &team, &[]), None);
    }
}
