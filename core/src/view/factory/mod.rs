//! The screen of the factory: the team, its workflows, and the works in the order the user needs them.

mod board;
pub mod kanban;
pub mod listing;
mod row;
mod sheet;

use std::collections::BTreeMap;

use serde::Serialize;

use crate::conversation::Conversation;
use crate::factory::agent::Agent;
use crate::factory::backlog::{Backlog, Todo};
use crate::factory::team::{MOST_AT_ONCE, Team, Workflow};
use crate::library::Library;
use crate::mind::Known;
use crate::text::plural;
use crate::view::canvas::Face;
use crate::view::entry::{NO_FOLDER, Project, key_of};
pub use crate::view::factory::board::free;
use crate::view::factory::board::{Floor, Sheet, Shelf, waits};
use crate::view::factory::kanban::Kanban;
use crate::view::factory::row::{Lot, Place, lots};
use crate::view::factory::sheet::{AgentSheet, FlowSheet};
use crate::view::job::holder;
use crate::view::pick::Pick;
use crate::view::standing::Tone;
use crate::view::tree::projects;

/// When each agent wakes up next, by its id, in words. Those that never do are absent.
pub type Calendar = BTreeMap<String, String>;

/// Who a task is given to when the user takes part: a session.
pub const SESSION: &str = "session";

/// What the user looks at: one agent, one workflow, one task, or everything.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub struct Look {
    /// The agent, "" for none.
    pub agent: String,
    /// The workflow, "" for none.
    pub flow: String,
    /// The task, "" for none.
    pub task: String,
    /// The board is shown in columns.
    pub columns: bool,
    /// The only project the columns show, "" for all.
    pub project: String,
}

/// Everything the screen shows.
#[derive(Debug, Serialize)]
pub struct Factory<'a> {
    /// No work starts.
    pub halted: bool,
    /// How many works can be under way at once.
    pub at_once: Vec<Pick>,
    /// What the factory does now, in a few words.
    pub status: String,
    /// Works and tasks that wait for the user, in the whole factory.
    pub you: usize,
    /// Nobody is there yet: a ready team can be hired.
    pub blank: bool,
    /// The team.
    pub agents: Vec<Mate>,
    /// The workflows.
    pub flows: Vec<Route<'a>>,
    /// The works of the agent or the workflow looked at. The empty ones are left out.
    pub lots: Vec<Lot>,
    /// The board: tasks by project. Empty in columns, and when something is looked at.
    pub board: Vec<Shelf>,
    /// The same in columns, when it is asked for.
    pub kanban: Option<Kanban>,
    /// The agent looked at.
    pub agent: Option<AgentSheet<'a>>,
    /// The workflow looked at.
    pub flow: Option<FlowSheet<'a>>,
    /// The task looked at.
    pub task: Option<Sheet<'a>>,
    /// The line that gives work.
    pub give: Give,
}

/// A teammate in the list.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Mate {
    /// Who it is.
    pub face: Face,
    /// How it calls the user.
    pub tone: Tone,
    /// It rests.
    pub paused: bool,
    /// The one thing to know now.
    pub label: String,
}

/// A workflow in the list.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Route<'a> {
    /// Its id.
    pub id: &'a str,
    /// Its name.
    pub name: &'a str,
    /// How it calls the user.
    pub tone: Tone,
    /// The one thing to know now.
    pub label: String,
}

/// The line that gives work: to whom, and where.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Give {
    /// What the line says when it is empty.
    pub hint: String,
    /// Why nothing can be given, "" when it can.
    pub closed: &'static str,
    /// Who can take it. A single one when it is looked at.
    pub to: Vec<Target>,
    /// Where it can be done. The first one is the most likely.
    pub projects: Vec<Project>,
}

/// Who can take a work.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Target {
    /// The agent, the workflow, the session, or "" for nobody yet.
    pub id: String,
    /// Its name.
    pub label: String,
    /// What it is about: a role, steps, or "".
    pub about: String,
    /// What giving it does, on the button.
    pub act: String,
    /// What happens then, in a sentence.
    pub then: String,
    /// What kind of taker it is.
    pub kind: Kind,
    /// Its portrait, for an agent.
    pub face: Option<Face>,
}

/// What kind of taker a target is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Nobody yet.
    Later,
    /// A session with the user.
    Session,
    /// An agent.
    Agent,
    /// A workflow.
    Flow,
}

/// Why a work that was just given does not start yet, in words. "" when it starts.
pub fn delay(team: &Team, all: &[Conversation], id: &str) -> String {
    Floor::of(team, all).delay(id)
}

/// How many works of the factory wait for the user.
pub fn calls(backlog: &Backlog, all: &[Conversation]) -> usize {
    let works = all.iter().filter(|c| c.is_work());
    works.filter(|c| waits(backlog, c)).count()
}

impl<'a> Factory<'a> {
    /// The screen, for what is looked at. `all` holds the sessions of the user too: they go first. `known` are the
    /// models an agent can be given: only the page of an agent needs them.
    pub fn of(
        team: &'a Team,
        backlog: &'a Backlog,
        all: &[Conversation],
        library: &Library,
        calendar: &Calendar,
        look: &Look,
        known: &[Known],
    ) -> Self {
        let works: Vec<&Conversation> = all.iter().filter(|c| c.is_work()).collect();
        let folders = folders(all, team, library, backlog);
        let agent = team.agent(&look.agent).ok();
        let flow = team.flow(&look.flow).ok();
        let task = backlog.todo(&look.task).ok();
        let floor = Floor::of(team, all);
        let shown = |c: &&&Conversation| {
            let Some(job) = &c.job else { return false };
            agent.is_none_or(|agent| job.agent(&agent.id).is_some())
                && flow.is_none_or(|flow| job.flow == flow.id)
        };
        let shown: Vec<&Conversation> = works.iter().filter(shown).copied().collect();
        // Plans are of agents: a workflow has none.
        let planned = team
            .agents
            .iter()
            .filter(|one| flow.is_none() && agent.is_none_or(|agent| agent.id == one.id));
        let lots = if agent.is_some() || flow.is_some() {
            lots(&shown, planned, team, calendar, sessions_fill(team, all))
        } else {
            Vec::new()
        };
        let main = agent.is_none() && flow.is_none() && task.is_none();
        let board = if main && !look.columns {
            floor.shelves(backlog, calendar, &folders)
        } else {
            Vec::new()
        };
        let kanban = (main && look.columns).then(|| Kanban::of(&floor, backlog, &look.project));
        // A session only counts here for the task it has: it calls from its own list too.
        let sessions = all.iter().filter(|c| {
            let open = |todo: &Todo| !todo.is_done() && todo.link == c.id;
            !c.is_work() && Place::of(c) == Place::You && backlog.todos.iter().any(open)
        });
        let you = calls(backlog, all) + sessions.count();
        let waiting: Vec<&Conversation> = works
            .iter()
            .copied()
            .filter(|c| waits(backlog, c))
            .collect();
        Self {
            halted: team.halted,
            at_once: (1..=MOST_AT_ONCE)
                .map(|works| {
                    let on = works == team.at_once();
                    Pick::new(works.to_string(), format!("{works} at a time"), on)
                })
                .collect(),
            status: status(team, &works),
            you,
            blank: team.agents.is_empty() && team.flows.is_empty(),
            agents: team
                .agents
                .iter()
                .map(|one| mate(one, &works, &waiting, calendar, team.halted))
                .collect(),
            flows: team.flows.iter().map(|one| route(one, &waiting)).collect(),
            lots,
            board,
            kanban,
            agent: agent.map(|agent| AgentSheet::of(agent, team, &folders, known)),
            flow: flow.map(|flow| FlowSheet::of(flow, team)),
            task: task.map(|todo| floor.sheet(todo)),
            give: give(team, agent, flow, &folders, last_used(all)),
        }
    }
}

/// The sessions of the user that work, or are in line, take every place: the factory waits.
fn sessions_fill(team: &Team, all: &[Conversation]) -> bool {
    let sessions = all.iter().filter(|c| !c.is_work() && c.phase.under_way());
    sessions.count() >= team.at_once()
}

/// Who works now, in a few words. `None` for nobody.
fn doing(works: &[&Conversation]) -> Option<String> {
    let mut names: Vec<String> = Vec::new();
    for c in works.iter().filter(|c| Place::of(c) == Place::Now) {
        let name = holder(c).name;
        if !names.contains(&name) {
            names.push(name);
        }
    }
    match names.as_slice() {
        [] => None,
        [one] => Some(format!("{one} works")),
        [one, other] => Some(format!("{one} and {other} work")),
        more => Some(format!("{} agents work", more.len())),
    }
}

/// What the factory does now.
fn status(team: &Team, works: &[&Conversation]) -> String {
    let at = |place| works.iter().filter(|c| Place::of(c) == place).count();
    let line = at(Place::Next);
    let line = (line > 0).then(|| format!("{line} in line"));
    let halted = team.halted.then(|| "Paused".to_owned());
    let parts: Vec<String> = [halted, doing(works), line].into_iter().flatten().collect();
    if parts.is_empty() {
        "The team is at rest".into()
    } else {
        parts.join(", ")
    }
}

/// A teammate, with the one thing to know now.
fn mate(
    agent: &Agent,
    works: &[&Conversation],
    waiting: &[&Conversation],
    calendar: &Calendar,
    halted: bool,
) -> Mate {
    let has = |c: &&&Conversation| holder(c).id == agent.id;
    let at = |place| {
        let own = works.iter().filter(has);
        own.filter(|c| Place::of(c) == place).count()
    };
    let (you, line) = (waiting.iter().filter(has).count(), at(Place::Next));
    let (tone, label) = if you > 0 {
        (Tone::Needs, format!("{you} for you"))
    } else if at(Place::Now) > 0 {
        (Tone::Running, "Working".into())
    } else if !agent.on {
        let label = match (agent.started, agent.why.is_empty()) {
            (false, _) => "Not started",
            // The whole factory is paused: it is said once, above.
            (true, true) if halted => "",
            (true, _) => "Paused",
        };
        // One that paused itself has something to say.
        let tone = if agent.why.is_empty() {
            Tone::Calm
        } else {
            Tone::Bad
        };
        (tone, label.into())
    } else if line > 0 {
        (Tone::Calm, format!("{line} in line"))
    } else {
        let next = calendar.get(&agent.id).cloned();
        (Tone::Calm, next.unwrap_or_else(|| "At rest".into()))
    };
    Mate {
        face: Face::of(agent),
        tone,
        paused: !agent.on,
        label,
    }
}

/// A workflow, with the one thing to know now.
fn route<'a>(flow: &'a Workflow, waiting: &[&Conversation]) -> Route<'a> {
    let own = |c: &&&Conversation| c.job.as_ref().is_some_and(|job| job.flow == flow.id);
    let you = waiting.iter().filter(own).count();
    let (tone, label) = if you > 0 {
        (Tone::Needs, format!("{you} for you"))
    } else {
        (Tone::Calm, plural(flow.graph.steps().len(), "step"))
    };
    Route {
        id: &flow.id,
        name: &flow.name,
        tone,
        label,
    }
}

/// Every folder the user worked in, and the ones of the team.
fn folders(
    all: &[Conversation],
    team: &Team,
    library: &Library,
    backlog: &Backlog,
) -> Vec<Project> {
    let mut folders = projects(all, library);
    folders.retain(|project| project.key != NO_FOLDER);
    for folder in team.agents.iter().flat_map(|agent| &agent.projects) {
        if folders.iter().all(|project| project.key != *folder) {
            folders.push(Project::of(Some(folder)));
        }
    }
    for todo in &backlog.todos {
        if !todo.is_done()
            && !todo.project.is_empty()
            && folders.iter().all(|project| project.key != todo.project)
        {
            folders.push(Project::of(Some(&todo.project)));
        }
    }
    folders
}

/// The folder something happened in last.
fn last_used(all: &[Conversation]) -> Option<&str> {
    let placed = all.iter().filter(|c| c.source.is_some());
    let last = placed.max_by(|one, other| one.updated.total_cmp(&other.updated));
    last.map(key_of)
}

/// Who can be given work, and where. The folder that comes first is the one of the agent, else the `last` used.
fn give(
    team: &Team,
    agent: Option<&Agent>,
    flow: Option<&Workflow>,
    folders: &[Project],
    last: Option<&str>,
) -> Give {
    let then = |works: String, commits: bool| {
        if team.halted {
            "Everything is paused: it waits in line until you resume.".into()
        } else if commits {
            format!(
                "{works} on a copy, and commits in your folder without asking once it is proved."
            )
        } else {
            format!("{works} on a copy. Your files do not change until you accept.")
        }
    };
    let mates = team
        .agents
        .iter()
        .filter(|one| one.on && flow.is_none() && agent.is_none_or(|agent| agent.id == one.id))
        .map(|one| Target {
            id: one.id.clone(),
            label: one.name.clone(),
            about: one.role.clone(),
            act: format!("Give to {}", one.name),
            then: then(format!("{} works", one.name), one.may.commit),
            kind: Kind::Agent,
            face: Some(Face::of(one)),
        });
    let flows = team
        .flows
        .iter()
        .filter(|one| {
            let runs = !one.graph.steps().is_empty();
            runs && agent.is_none() && flow.is_none_or(|flow| flow.id == one.id)
        })
        .map(|one| Target {
            id: one.id.clone(),
            label: one.name.clone(),
            about: plural(one.graph.steps().len(), "step"),
            act: format!("Give to {}", one.name),
            then: then("The team works".into(), false),
            kind: Kind::Flow,
            face: None,
        });
    let name = agent
        .map(|agent| &agent.name)
        .or(flow.map(|flow| &flow.name));
    let anyone = [
        (
            Kind::Later,
            "",
            "Nobody yet",
            "Add task",
            "It stays in the list. Nothing starts until you give it to someone.",
        ),
        (
            Kind::Session,
            SESSION,
            "A session with me",
            "Start a session",
            "A new session starts with these words, and you follow it there.",
        ),
    ];
    let anyone = anyone.into_iter().filter(|_| name.is_none());
    let anyone = anyone.map(|(kind, id, label, act, then)| Target {
        id: id.into(),
        label: label.into(),
        about: String::new(),
        act: act.into(),
        then: then.into(),
        kind,
        face: None,
    });
    let to: Vec<Target> = anyone.chain(mates).chain(flows).collect();
    let own = agent.and_then(|agent| agent.projects.first());
    let likely = own.map(String::as_str).or(last);
    let mut projects = folders.to_vec();
    projects.sort_by_key(|project| Some(project.key.as_str()) != likely);
    projects.push(Project::of(None));
    Give {
        hint: name.map_or(
            "What has to be done? The first line is the title".into(),
            |name| format!("Give work to {name}"),
        ),
        closed: match (to.is_empty(), agent) {
            (false, _) => "",
            (_, Some(agent)) if agent.started => "It is paused. Resume it to give it work.",
            (_, Some(_)) => "Start it to give it work.",
            _ => "This workflow has no step yet.",
        },
        to,
        projects,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{Ending, Phase, Role};
    use crate::factory::job::Job;

    /// A ready team, and works at each moment: finished with files, asked, running, in line.
    fn scene() -> (Team, Vec<Conversation>) {
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        let agent = |at: usize| Job::alone(&team.agents[at], false);
        let flow = Job::through(&team.flows[1], &team.agents);
        let mut all = Vec::new();
        for (at, job) in [agent(0), agent(2), flow, agent(4), agent(3)]
            .into_iter()
            .enumerate()
        {
            let mut c = Conversation::new(format!("c{at}"), Some("/p/shop".into()), 0.0);
            let now = f64::from(u8::try_from(at).unwrap());
            c.enlist(job, Role::User, "do it", format!("work {at}"), now);
            all.push(c);
        }
        for c in &mut all[..3] {
            c.begin_work(10.0);
        }
        all[1].end_work(Ending::Blocked, &[], 20.0);
        all[0].end_work(Ending::Stopped, &[], 20.0);
        (team, all)
    }

    fn view<'a>(
        team: &'a Team,
        backlog: &'a Backlog,
        all: &[Conversation],
        look: &Look,
    ) -> Factory<'a> {
        let calendar = Calendar::from([(team.agents[1].id.clone(), "02:00".to_owned())]);
        Factory::of(
            team,
            backlog,
            all,
            &Library::default(),
            &calendar,
            look,
            &[],
        )
    }

    fn names(view: &Factory<'_>) -> Vec<(&'static str, usize)> {
        view.lots
            .iter()
            .map(|lot| (lot.name, lot.rows.len()))
            .collect()
    }

    fn board_names(view: &Factory<'_>) -> Vec<(String, usize)> {
        view.board
            .iter()
            .map(|shelf| (shelf.name.clone(), shelf.lines.len()))
            .collect()
    }

    #[test]
    fn works_come_in_the_order_they_are_needed() {
        let (team, all) = scene();
        let backlog = Backlog::default();
        let view = view(&team, &backlog, &all, &Look::default());
        assert!(view.lots.is_empty());
        assert_eq!(
            board_names(&view),
            [
                ("shop".to_owned(), 4),
                ("On their own".to_owned(), 1),
                ("Done".to_owned(), 1)
            ]
        );
        assert_eq!(view.board[0].key, "/p/shop");
        assert!(view.board[0].calls && !view.board[0].folded);
        assert_eq!(view.board[0].sum, "1 for you");
        assert_eq!(view.board[1].key, "own");
        assert_eq!(view.board[1].sum, "1 planned");
        assert_eq!(view.board[2].key, "done");
        assert!(view.board[2].folded && !view.board[2].calls);
        assert_eq!(view.board[2].sum, "1");
        assert!(view.board[0].lines[0].calls);
        assert_eq!(view.board[0].lines[1].row.label, "Sam works");
        assert!(view.board[0].lines[2].row.label.starts_with("Next, "));
        assert!(view.board[0].lines[3].row.label.starts_with("In line, "));
        assert_eq!(
            (view.you, view.status.as_str()),
            (1, "Sam works, 2 in line")
        );
        let label = |at: usize| view.agents[at].label.as_str();
        assert_eq!(
            (label(0), label(1), label(2), label(3)),
            ("At rest", "02:00", "1 for you", "1 in line")
        );
        assert_eq!(view.flows[1].label, "2 steps");
    }

    #[test]
    fn work_goes_by_default_where_something_happened_last() {
        let (team, _) = scene();
        let placed = |folder: &str, at: f64| {
            let mut c = Conversation::new(folder.into(), Some(folder.into()), 0.0);
            c.updated = at;
            c
        };
        let mut nowhere = Conversation::new("n".into(), None, 0.0);
        nowhere.updated = 9.0;
        let all = [placed("/a", 1.0), placed("/b", 3.0), nowhere];
        let backlog = Backlog::default();
        let view = view(&team, &backlog, &all, &Look::default());
        assert_eq!(view.give.projects[0].key, "/b");
    }

    #[test]
    fn several_work_at_once_when_the_user_says_so() {
        let (mut team, mut all) = scene();
        let backlog = Backlog::default();
        let mut session = Conversation::new("s".into(), None, 0.0);
        session.phase = Phase::Working;
        all.push(session);
        let line = |team: &Team, all: &[Conversation]| {
            let view = view(team, &backlog, all, &Look::default());
            (view.status, view.board[0].lines[2].row.label.clone())
        };
        let (status, waits) = line(&team, &all);
        assert_eq!(status, "Sam works, 2 in line");
        assert_eq!(waits, "Your sessions go first");
        // There is room beside the session: the factory no longer waits for it.
        team.allow(3).unwrap();
        all[3].begin_work(11.0);
        let (status, waits) = line(&team, &all);
        assert_eq!(status, "Sam and Ada work, 1 in line");
        assert_eq!(waits, "Ada works");
        all[4].begin_work(12.0);
        let three = view(&team, &backlog, &all, &Look::default());
        assert_eq!(three.status, "3 agents work");
        let on: Vec<&str> = three
            .at_once
            .iter()
            .filter(|one| one.on)
            .map(|one| &*one.label)
            .collect();
        assert_eq!((three.at_once.len(), on), (8, vec!["3 at a time"]));
    }

    #[test]
    fn looking_at_someone_shows_what_they_take_part_in() {
        let (team, all) = scene();
        let backlog = Backlog::default();
        let look = Look {
            agent: team.agents[2].id.clone(),
            ..Look::default()
        };
        let sam = view(&team, &backlog, &all, &look);
        assert_eq!(names(&sam), [("For you", 1), ("Working now", 1)]);
        assert!(sam.board.is_empty());
        assert_eq!(
            (sam.give.to.len(), sam.give.hint.as_str()),
            (1, "Give work to Sam")
        );
        assert!(sam.agent.is_some() && sam.flow.is_none());
        let look = Look {
            flow: team.flows[1].id.clone(),
            ..Look::default()
        };
        let fix = view(&team, &backlog, &all, &look);
        assert_eq!(names(&fix), [("Working now", 1)]);
        assert!(fix.board.is_empty());
        assert_eq!(fix.give.to[0].kind, Kind::Flow);
    }

    #[test]
    fn looking_at_a_task_shows_its_sheet() {
        let (team, all) = scene();
        let mut backlog = Backlog::default();
        let id = backlog.add("Fix the shop", "/p/shop", 0.0).unwrap();
        let look = Look {
            task: id.clone(),
            ..Look::default()
        };
        let view = view(&team, &backlog, &all, &look);
        assert!(view.board.is_empty() && view.lots.is_empty());
        assert_eq!(view.task.as_ref().map(|sheet| sheet.id), Some(id.as_str()));
        assert!(view.task.as_ref().is_some_and(|sheet| sheet.movable));
    }

    #[test]
    fn nothing_is_given_to_who_rests() {
        let (mut team, _) = scene();
        team.agents[0].turn(false, 1.0).unwrap();
        let backlog = Backlog::default();
        let look = Look {
            agent: team.agents[0].id.clone(),
            ..Look::default()
        };
        let iris = view(&team, &backlog, &[], &look);
        assert!(iris.give.to.is_empty() && iris.give.closed.contains("paused"));
        assert_eq!(iris.agents[0].label, "Paused");
        let everyone = view(&team, &backlog, &[], &Look::default());
        assert_eq!(everyone.give.to.len(), 8);
        assert_eq!(everyone.give.to[0].label, "Nobody yet");
        assert_eq!(everyone.give.to[0].kind, Kind::Later);
        assert_eq!(everyone.give.to[1].id, SESSION);
        assert_eq!(everyone.give.to[1].kind, Kind::Session);
        assert_eq!(everyone.status, "The team is at rest");
        let said = |give: &Give, at: usize| (give.to[at].act.clone(), give.to[at].then.clone());
        let (act, then) = said(&everyone.give, 0);
        assert!(act == "Add task" && then.contains("Nothing starts"));
        let (act, then) = said(&everyone.give, 2);
        let name = &everyone.give.to[2].label;
        assert!(act == format!("Give to {name}") && then.starts_with(name));
        assert!(then.contains("until you accept"));
        let sam = everyone.give.to[2].id.clone();
        let sam = team.agents.iter_mut().find(|one| one.id == sam).unwrap();
        sam.may.commit = true;
        let alone = view(&team, &backlog, &[], &Look::default());
        assert!(said(&alone.give, 2).1.contains("without asking"));
        team.halted = true;
        let halted = view(&team, &backlog, &[], &Look::default());
        assert!(said(&halted.give, 2).1.contains("until you resume"));
        assert_eq!(
            (halted.agents[0].paused, halted.agents[0].label.as_str()),
            (true, "")
        );
        team.agents[0].why = "no answer".into();
        let halted = view(&team, &backlog, &[], &Look::default());
        assert_eq!(halted.agents[0].label, "Paused", "it has something to say");
    }
}
