//! The page of an agent and the page of a workflow, with every choice the user has there.

use serde::Serialize;

use crate::factory::agent::{Agent, FACES, LIMITS, Wake};
use crate::factory::team::{Team, Workflow};
use crate::mind::Known;
use crate::view::canvas::{Canvas, Face};
use crate::view::entry::Project;
use crate::view::mind::MindView;
use crate::view::pick::Pick;

/// What an agent that has nothing to do is missing.
const NO_MISSION: &str = "Write its mission: you can then talk to it in any session.";
/// What one that can only be talked to is missing.
const NO_PROOF: &str =
    "You can talk to it in any session. To work without you, it needs to know when it is done.";

/// Everything the user can set in an agent.
#[derive(Debug, PartialEq, Serialize)]
pub struct AgentSheet<'a> {
    /// Its rules, as they are.
    #[serde(flatten)]
    pub agent: &'a Agent,
    /// What it still needs, or what to know. "" for nothing.
    pub hint: &'static str,
    /// It can be put to work.
    pub can_start: bool,
    /// It can be put to rest.
    pub can_pause: bool,
    /// The workflows it takes part in.
    pub flows: Vec<Pick>,
    /// What can wake it up.
    pub wakes: Vec<Pick>,
    /// The models and the efforts there are.
    pub brain: MindView,
    /// How long it can be given.
    pub limits: Vec<Pick>,
    /// Where it can work.
    pub folders: Vec<Pick>,
    /// What it can be allowed.
    pub rights: Vec<Pick>,
    /// What it can be allowed when it works alone.
    pub alone: Vec<Pick>,
    /// The portraits there are.
    pub faces: &'static [&'static str],
}

impl<'a> AgentSheet<'a> {
    /// The page of an agent. `folders` are the ones the user works in.
    pub(super) fn of(agent: &'a Agent, team: &Team, folders: &[Project], known: &[Known]) -> Self {
        let flows = team.flows.iter().filter(|flow| {
            let mut nodes = flow.graph.nodes.iter();
            nodes.any(|node| node.who == agent.id)
        });
        let wake = |wake: Wake| {
            let value = match wake {
                Wake::Work => "work",
                Wake::Commit => "commit",
                Wake::Quarter => "quarter",
                Wake::Night => "night",
                Wake::Monday => "monday",
            };
            Pick::new(value, wake.label(), wake == agent.wake)
        };
        let limit = |minutes: u32| {
            let label = if minutes < 60 {
                format!("{minutes} min")
            } else {
                format!("{} h", minutes / 60)
            };
            Pick::new(minutes.to_string(), label, minutes == agent.limit)
        };
        let folder = |project: &Project| {
            let on = agent.projects.contains(&project.folder);
            Pick::new(&project.folder, &project.label, on)
        };
        Self {
            hint: match agent.wake {
                _ if agent.mission.trim().is_empty() => NO_MISSION,
                _ if !agent.ready() => NO_PROOF,
                Wake::Commit if agent.projects.is_empty() => {
                    "It wakes up at each commit: choose the projects it looks at."
                }
                _ => "",
            },
            can_start: !agent.on && agent.ready(),
            can_pause: agent.on,
            flows: flows
                .map(|flow| Pick::new(&flow.id, &flow.name, true))
                .collect(),
            wakes: Wake::ALL.into_iter().map(wake).collect(),
            brain: MindView::of_agent(&agent.mind, known),
            limits: LIMITS.into_iter().map(limit).collect(),
            folders: folders.iter().map(folder).collect(),
            rights: vec![
                Pick::new("write", "Write in a private copy", agent.may.write),
                Pick::new("run", "Run commands", agent.may.run),
            ],
            alone: vec![Pick {
                off_limits: !agent.may.write,
                ..Pick::new(
                    "commit",
                    "Commit without you, when its proof passes",
                    agent.may.commit,
                )
            }],
            faces: &FACES,
            agent,
        }
    }
}

/// The page of a workflow.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct FlowSheet<'a> {
    /// Its id.
    pub id: &'a str,
    /// Its name.
    pub name: &'a str,
    /// What a step may be done for: "chapter". "" when nobody said it.
    pub part: &'a str,
    /// What to settle with the user before the plan.
    pub settle: &'a str,
    /// What is drawn.
    pub canvas: Canvas<'a>,
    /// Who can be given a step, the user last.
    pub people: Vec<Face>,
}

impl<'a> FlowSheet<'a> {
    /// The page of a workflow.
    pub(super) fn of(flow: &'a Workflow, team: &Team) -> Self {
        let me = Face::find(&[], crate::factory::graph::ME);
        Self {
            id: &flow.id,
            name: &flow.name,
            part: &flow.part,
            settle: &flow.settle,
            canvas: Canvas::of(&flow.graph, flow.part_name(), &team.agents),
            people: team.agents.iter().map(Face::of).chain([me]).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::factory::agent::Change;

    #[test]
    fn an_agent_shows_every_choice_and_what_it_still_needs() {
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        team.agents[2].projects = vec!["/p/shop".into()];
        let folders = [Project::of(Some("/p/shop")), Project::of(Some("/p/lab"))];
        let sam = AgentSheet::of(&team.agents[2], &team, &folders, &[]);
        assert_eq!(sam.flows.len(), 2);
        assert_eq!((sam.folders[0].on, sam.folders[1].on), (true, false));
        assert_eq!(
            (sam.limits[2].label.as_str(), sam.limits[2].on),
            ("2 h", true)
        );
        assert!(sam.can_pause && !sam.can_start && sam.hint.is_empty());
        // Every value is one the change understands.
        for wake in &sam.wakes {
            assert!(serde_json::from_value::<Wake>(wake.value.clone().into()).is_ok());
        }
        let hugo = AgentSheet::of(&team.agents[1], &team, &folders, &[]);
        assert!(hugo.alone[0].off_limits);
        let new = team.hire();
        let sheet = AgentSheet::of(team.agent(&new).unwrap(), &team, &folders, &[]);
        assert_eq!((sheet.hint, sheet.can_start), (NO_MISSION, false));
        team.agent_mut(&new).unwrap().mission = "be harsh".into();
        let sheet = AgentSheet::of(team.agent(&new).unwrap(), &team, &folders, &[]);
        assert_eq!((sheet.hint, sheet.can_start), (NO_PROOF, false));
    }

    #[test]
    fn an_agent_is_given_a_model_and_an_effort() {
        let (mut team, known) = (Team::default(), crate::mind::tests::two());
        let id = team.hire();
        let agent = team.agent_mut(&id).unwrap();
        let change = |model: &str, effort: &str| Change {
            model: Some(model.into()),
            effort: Some(effort.into()),
            ..Change::default()
        };
        agent.change(change("glimmer", "low"), &known, 1.0).unwrap();
        assert!(agent.change(change("gpt", ""), &known, 1.0).is_err());
        let sheet = AgentSheet::of(team.agent(&id).unwrap(), &team, &[], &known);
        let on = |picks: &[Pick]| picks.iter().find(|pick| pick.on).unwrap().value.clone();
        assert_eq!(on(&sheet.brain.models), "glimmer");
        assert_eq!(on(&sheet.brain.efforts), "low");
        assert!(sheet.brain.note.contains("Glimmer is not loaded"));
    }

    #[test]
    fn a_workflow_offers_the_team_and_the_user() {
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        let sheet = FlowSheet::of(&team.flows[0], &team);
        assert_eq!(sheet.people.len(), 6);
        assert_eq!(sheet.people[5].name, "You");
        assert_eq!(sheet.canvas.steps.len(), 7);
    }
}
