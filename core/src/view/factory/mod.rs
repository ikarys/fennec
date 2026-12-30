//! The screen of the factory: the team, its workflows, and the works in the order the user needs them.

mod row;
mod sheet;

use std::collections::BTreeMap;

use serde::Serialize;

use crate::conversation::Conversation;
use crate::factory::agent::Agent;
use crate::factory::team::{Team, Workflow};
use crate::library::Library;
use crate::mind::Known;
use crate::text::plural;
use crate::view::canvas::Face;
use crate::view::entry::{NO_FOLDER, Project};
use crate::view::factory::row::{Lot, Place, lots};
use crate::view::factory::sheet::{AgentSheet, FlowSheet};
use crate::view::job::holder;
use crate::view::standing::Tone;
use crate::view::tree::projects;

/// When each agent wakes up next, by its id, in words. Those that never do are absent.
pub type Calendar = BTreeMap<String, String>;

/// What the user looks at: one agent, one workflow, or everything.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub struct Look {
    /// The agent, "" for none.
    pub agent: String,
    /// The workflow, "" for none.
    pub flow: String,
}

/// Everything the screen shows.
#[derive(Debug, Serialize)]
pub struct Factory<'a> {
    /// No work starts.
    pub halted: bool,
    /// What the factory does now, in a few words.
    pub status: String,
    /// Works that wait for the user, in the whole factory.
    pub you: usize,
    /// Nobody is there yet: a ready team can be hired.
    pub blank: bool,
    /// The team.
    pub agents: Vec<Mate>,
    /// The workflows.
    pub flows: Vec<Route<'a>>,
    /// The works of what is looked at. The empty ones are left out.
    pub lots: Vec<Lot>,
    /// The agent looked at.
    pub agent: Option<AgentSheet<'a>>,
    /// The workflow looked at.
    pub flow: Option<FlowSheet<'a>>,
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
    /// The agent or the workflow.
    pub id: String,
    /// Its name.
    pub label: String,
    /// It is a workflow.
    pub flow: bool,
}

/// How many works of the factory wait for the user.
pub fn calls(all: &[Conversation]) -> usize {
    let works: Vec<&Conversation> = all.iter().filter(|c| c.job.is_some()).collect();
    waiting(&works, |_| true)
}

impl<'a> Factory<'a> {
    /// The screen, for what is looked at. `all` holds the sessions of the user too: they go first. `known` are the
    /// models an agent can be given: only the page of an agent needs them.
    pub fn of(
        team: &'a Team,
        all: &[Conversation],
        library: &Library,
        calendar: &Calendar,
        look: &Look,
        known: &[Known],
    ) -> Self {
        let works: Vec<&Conversation> = all.iter().filter(|c| c.job.is_some()).collect();
        let folders = folders(all, team, library);
        let agent = team.agent(&look.agent).ok();
        let flow = team.flow(&look.flow).ok();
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
        Self {
            halted: team.halted,
            status: status(team, &works),
            you: waiting(&works, |_| true),
            blank: team.agents.is_empty() && team.flows.is_empty(),
            agents: team
                .agents
                .iter()
                .map(|one| mate(one, &works, calendar))
                .collect(),
            flows: team.flows.iter().map(|one| route(one, &works)).collect(),
            lots: lots(&shown, planned, team, calendar, sessions_work(all)),
            give: give(team, agent, flow, &folders),
            agent: agent.map(|agent| AgentSheet::of(agent, team, &folders, known)),
            flow: flow.map(|flow| FlowSheet::of(flow, team)),
        }
    }
}

/// How many works wait for the user, among those that count.
fn waiting(works: &[&Conversation], counts: impl Fn(&Conversation) -> bool) -> usize {
    let waits = |c: &&&Conversation| Place::of(c) == Place::You && counts(c);
    works.iter().filter(waits).count()
}

/// A session of the user works, or is in line: the factory waits.
fn sessions_work(all: &[Conversation]) -> bool {
    all.iter().any(|c| c.job.is_none() && c.phase.under_way())
}

/// What the factory does now.
fn status(team: &Team, works: &[&Conversation]) -> String {
    let at = |place| works.iter().filter(|c| Place::of(c) == place).count();
    let now = works.iter().find(|c| Place::of(c) == Place::Now);
    let doing = now.map(|c| format!("{} works", holder(c).name));
    let line = at(Place::Next);
    let line = (line > 0).then(|| format!("{line} in line"));
    let halted = team.halted.then(|| "Paused".to_owned());
    let parts: Vec<String> = [halted, doing, line].into_iter().flatten().collect();
    if parts.is_empty() {
        "Nothing under way".into()
    } else {
        parts.join(", ")
    }
}

/// A teammate, with the one thing to know now.
fn mate(agent: &Agent, works: &[&Conversation], calendar: &Calendar) -> Mate {
    let has = |c: &Conversation| holder(c).id == agent.id;
    let at = |place| {
        let own = works.iter().filter(|c| has(c) && Place::of(c) == place);
        own.count()
    };
    let (you, line) = (waiting(works, has), at(Place::Next));
    let (tone, label) = if you > 0 {
        (Tone::Needs, format!("{you} for you"))
    } else if at(Place::Now) > 0 {
        (Tone::Running, "Working".into())
    } else if !agent.on {
        let label = if agent.started {
            "Paused"
        } else {
            "Not started"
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
fn route<'a>(flow: &'a Workflow, works: &[&Conversation]) -> Route<'a> {
    let own = |c: &Conversation| c.job.as_ref().is_some_and(|job| job.flow == flow.id);
    let you = waiting(works, own);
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
fn folders(all: &[Conversation], team: &Team, library: &Library) -> Vec<Project> {
    let mut folders = projects(all, library);
    folders.retain(|project| project.key != NO_FOLDER);
    for folder in team.agents.iter().flat_map(|agent| &agent.projects) {
        if folders.iter().all(|project| project.key != *folder) {
            folders.push(Project::of(Some(folder)));
        }
    }
    folders
}

/// Who can be given work, and where.
fn give(team: &Team, agent: Option<&Agent>, flow: Option<&Workflow>, folders: &[Project]) -> Give {
    let mates = team
        .agents
        .iter()
        .filter(|one| one.on && flow.is_none() && agent.is_none_or(|agent| agent.id == one.id));
    let flows = team.flows.iter().filter(|one| {
        let runs = !one.graph.steps().is_empty();
        runs && agent.is_none() && flow.is_none_or(|flow| flow.id == one.id)
    });
    let mates = mates.map(|one| Target {
        id: one.id.clone(),
        label: one.name.clone(),
        flow: false,
    });
    let to: Vec<Target> = mates
        .chain(flows.map(|one| Target {
            id: one.id.clone(),
            label: one.name.clone(),
            flow: true,
        }))
        .collect();
    let likely = agent.and_then(|agent| agent.projects.first());
    let mut projects = folders.to_vec();
    projects.sort_by_key(|project| Some(&project.key) != likely);
    projects.push(Project::of(None));
    let name = agent
        .map(|agent| &agent.name)
        .or(flow.map(|flow| &flow.name));
    Give {
        hint: name.map_or("Give work".into(), |name| format!("Give work to {name}")),
        closed: match (to.is_empty(), agent, flow) {
            (false, ..) => "",
            (_, Some(agent), _) if agent.started => "It is paused. Resume it to give it work.",
            (_, Some(_), _) => "Start it to give it work.",
            (_, _, Some(_)) => "This workflow has no step yet.",
            _ => "Hire someone to give work.",
        },
        to,
        projects,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{Ending, Role};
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

    fn view<'a>(team: &'a Team, all: &[Conversation], look: &Look) -> Factory<'a> {
        let calendar = Calendar::from([(team.agents[1].id.clone(), "02:00".to_owned())]);
        Factory::of(team, all, &Library::default(), &calendar, look, &[])
    }

    fn names(view: &Factory<'_>) -> Vec<(&'static str, usize)> {
        view.lots
            .iter()
            .map(|lot| (lot.name, lot.rows.len()))
            .collect()
    }

    #[test]
    fn works_come_in_the_order_they_are_needed() {
        let (team, all) = scene();
        let view = view(&team, &all, &Look::default());
        assert_eq!(
            names(&view),
            [
                ("For you", 1),
                ("Working now", 1),
                ("In line", 2),
                ("Planned", 1),
                ("Done", 1)
            ]
        );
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
    fn looking_at_someone_shows_what_they_take_part_in() {
        let (team, all) = scene();
        let look = Look {
            agent: team.agents[2].id.clone(),
            ..Look::default()
        };
        let sam = view(&team, &all, &look);
        assert_eq!(names(&sam), [("For you", 1), ("Working now", 1)]);
        assert_eq!(
            (sam.give.to.len(), sam.give.hint.as_str()),
            (1, "Give work to Sam")
        );
        assert!(sam.agent.is_some() && sam.flow.is_none());
        let look = Look {
            flow: team.flows[1].id.clone(),
            ..Look::default()
        };
        let fix = view(&team, &all, &look);
        assert_eq!(names(&fix), [("Working now", 1)]);
        assert!(fix.give.to[0].flow);
    }

    #[test]
    fn nothing_is_given_to_who_rests() {
        let (mut team, _) = scene();
        team.agents[0].turn(false, 1.0).unwrap();
        let look = Look {
            agent: team.agents[0].id.clone(),
            ..Look::default()
        };
        let iris = view(&team, &[], &look);
        assert!(iris.give.to.is_empty() && iris.give.closed.contains("paused"));
        assert_eq!(iris.agents[0].label, "Paused");
        let everyone = view(&team, &[], &Look::default());
        assert_eq!(everyone.give.to.len(), 6);
        assert_eq!(everyone.status, "Nothing under way");
    }
}
