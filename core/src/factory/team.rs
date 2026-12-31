//! The team, its workflows, and what the user changes in them.

use serde::{Deserialize, Serialize};

use crate::conversation::{Conversation, Refused};
use crate::factory::agent::{Agent, FACES, HUES, LIMITS, Rights};
use crate::factory::graph::{END, Edge, Graph, ME, Node, START};
use crate::text::shorten;

/// Longest text a step takes from the mission of its agent.
const DOES_WIDTH: usize = 90;
/// Longest name of a part.
const PART_WIDTH: usize = 40;
/// Longest text of what to settle.
const SETTLE_WIDTH: usize = 300;

/// Who passes the work to whom.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Workflow {
    /// Unique in the team.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What one part of the work is called, for the steps done for each: "chapter". "" for nothing special.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
    /// What to settle with the user before it starts. "" for nothing special.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub settle: String,
    /// Its steps.
    pub graph: Graph,
}

/// Everything the user set up in the factory.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Team {
    /// The teammates, the first hired first.
    pub agents: Vec<Agent>,
    /// The workflows, the oldest first.
    pub flows: Vec<Workflow>,
    /// No work starts.
    pub halted: bool,
    /// How many agents and workflows were ever made: an id is never used twice.
    made: usize,
}

/// Where a new step goes.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub enum Spot {
    /// Between two linked steps.
    Link {
        /// The one before.
        from: String,
        /// The one after.
        to: String,
    },
    /// Out of a step, side by side with what already follows it.
    Beside {
        /// The step it leaves.
        from: String,
        /// Place on the canvas, from the left.
        x: f64,
        /// Place on the canvas, from the top.
        y: f64,
    },
    /// Right after a step.
    After {
        /// That step.
        id: String,
    },
    /// Somewhere on the canvas, linked to nothing.
    Free {
        /// From the left.
        x: f64,
        /// From the top.
        y: f64,
    },
    /// Before the user decides.
    Last,
}

/// Where a step was put on the canvas.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Moved {
    /// The step.
    pub id: String,
    /// From the left.
    pub x: f64,
    /// From the top.
    pub y: f64,
}

/// One change of a workflow.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Edit {
    /// Another name.
    Rename {
        /// The name.
        name: String,
    },
    /// One more step.
    Add {
        /// Who does it.
        who: String,
        /// Where it goes.
        spot: Spot,
    },
    /// Who does a step, and what.
    Set {
        /// The step.
        id: String,
        /// Who does it.
        who: String,
        /// What it does.
        does: String,
    },
    /// Whether a step is done once for each part.
    Each {
        /// The step.
        id: String,
        /// It is.
        each: bool,
    },
    /// What a part is, and what to settle before the start.
    Frame {
        /// What one part is called.
        part: String,
        /// What to settle.
        settle: String,
    },
    /// Steps put somewhere else.
    Move {
        /// Where.
        steps: Vec<Moved>,
    },
    /// A link forward.
    Link {
        /// The step it leaves.
        from: String,
        /// The step it reaches.
        to: String,
    },
    /// Who gets back what a step refuses.
    Refuse {
        /// The step that refuses.
        from: String,
        /// Who gets it back, "" for nobody.
        to: String,
    },
    /// Steps and links taken out.
    Remove {
        /// The steps.
        #[serde(default)]
        steps: Vec<String>,
        /// The links.
        #[serde(default)]
        links: Vec<Edge>,
    },
    /// Everything lined up.
    Tidy,
}

/// There is no such agent any more.
const NO_AGENT: Refused = Refused("this agent is no longer on the team");
/// The parts could not follow each other through it.
const BROKEN: Refused = Refused(
    "A step done once would stand between two steps done for each part. Nothing was changed.",
);
/// There is no such workflow any more.
const NO_FLOW: Refused = Refused("this workflow is no longer there");

impl Team {
    /// An agent, by its id.
    pub fn agent(&self, id: &str) -> Result<&Agent, Refused> {
        self.agents
            .iter()
            .find(|agent| agent.id == id)
            .ok_or(NO_AGENT)
    }

    /// An agent, to change it.
    pub fn agent_mut(&mut self, id: &str) -> Result<&mut Agent, Refused> {
        self.agents
            .iter_mut()
            .find(|agent| agent.id == id)
            .ok_or(NO_AGENT)
    }

    /// A workflow, by its id.
    pub fn flow(&self, id: &str) -> Result<&Workflow, Refused> {
        self.flows.iter().find(|flow| flow.id == id).ok_or(NO_FLOW)
    }

    /// Adds an agent that has everything to learn. Gives its id.
    pub fn hire(&mut self) -> String {
        let id = self.free_id("a");
        let at = self.agents.len();
        self.agents.push(Agent {
            id: id.clone(),
            name: "New agent".into(),
            face: FACES[at % FACES.len()].into(),
            hue: at % HUES,
            limit: LIMITS[0],
            ..Agent::default()
        });
        id
    }

    /// Removes an agent, and its steps in every workflow.
    pub fn fire(&mut self, id: &str) -> Result<(), Refused> {
        self.agent(id)?;
        self.agents.retain(|agent| agent.id != id);
        for flow in &mut self.flows {
            let steps = flow.graph.nodes.iter().filter(|node| node.who == id);
            let steps: Vec<String> = steps.map(|node| node.id.clone()).collect();
            steps.iter().for_each(|step| flow.graph.remove(step));
        }
        Ok(())
    }

    /// Adds a workflow without any step. Gives its id.
    pub fn draw(&mut self) -> String {
        let id = self.free_id("w");
        self.flows.push(Workflow {
            id: id.clone(),
            name: "New workflow".into(),
            ..Workflow::default()
        });
        id
    }

    /// Removes a workflow.
    pub fn erase(&mut self, id: &str) -> Result<(), Refused> {
        self.flow(id)?;
        self.flows.retain(|flow| flow.id != id);
        Ok(())
    }

    /// Changes a workflow. Gives the id of the step it added, "" when it added none.
    pub fn edit(&mut self, id: &str, edit: Edit) -> Result<String, Refused> {
        self.flow(id)?;
        if let Edit::Add { who, .. } | Edit::Set { who, .. } = &edit
            && who != ME
        {
            self.agent(who)?;
        }
        let agents = &self.agents;
        let flow = self.flows.iter_mut().find(|flow| flow.id == id);
        let flow = flow.ok_or(NO_FLOW)?;
        // On a copy: what would break the parts changes nothing.
        let mut changed = flow.graph.clone();
        let graph = &mut changed;
        let mut added = String::new();
        match edit {
            Edit::Rename { name } => {
                let name = shorten(&name, DOES_WIDTH);
                flow.name = if name.is_empty() {
                    "New workflow".into()
                } else {
                    name
                };
            }
            Edit::Add { who, spot } => added = add(graph, agents, &who, spot),
            Edit::Set { id, who, does } => {
                if let Some(node) = graph.node_mut(&id).filter(|node| !node.who.is_empty()) {
                    (node.who, node.does) = (who, does.trim().to_owned());
                }
            }
            Edit::Each { id, each } => {
                if let Some(node) = graph.node_mut(&id).filter(|node| !node.who.is_empty()) {
                    node.each = each;
                }
            }
            Edit::Frame { part, settle } => {
                flow.part = shorten(&part, PART_WIDTH);
                flow.settle = shorten(&settle, SETTLE_WIDTH);
            }
            Edit::Move { steps } => {
                for Moved { id, x, y } in steps {
                    if let Some(node) = graph.node_mut(&id) {
                        (node.x, node.y) = (pixel(x), pixel(y));
                    }
                }
            }
            Edit::Link { from, to } => graph.link(&from, &to),
            Edit::Refuse { from, to } => graph.refuse(&from, &to),
            Edit::Remove { steps, links } => {
                links.iter().for_each(|link| graph.cut(link));
                steps.iter().for_each(|step| graph.remove(step));
            }
            Edit::Tidy => graph.tidy(),
        }
        // Put between two steps done for each part, it is one of them.
        if !added.is_empty() && changed.broken().is_some_and(|step| step.id == added) {
            changed
                .node_mut(&added)
                .into_iter()
                .for_each(|step| step.each = true);
        }
        if changed.broken().is_some() {
            return Err(BROKEN);
        }
        flow.graph = changed;
        Ok(added)
    }

    /// Hires a team that is ready, with two workflows, when there is nothing yet. None of them wakes up by itself.
    pub fn start_up(&mut self, now: f64) -> Result<(), Refused> {
        if !self.agents.is_empty() || !self.flows.is_empty() {
            return Err(Refused("there is a team already"));
        }
        let mut ids = Vec::new();
        for (name, role, face, may, limit, mission, done) in STARTERS {
            let id = self.hire();
            let agent = self.agent_mut(&id)?;
            (agent.name, agent.role, agent.face) = (name.into(), role.into(), face.into());
            (agent.mission, agent.done) = (mission.into(), done.into());
            (agent.may, agent.limit) = (may, limit);
            agent.turn(true, now)?;
            ids.push(id);
        }
        let step = |at: usize, who: usize, does: &str| {
            Node::step(
                &format!("s{at}"),
                ids.get(who).map_or(ME, String::as_str),
                does,
            )
        };
        for (name, graph) in [
            (
                "Feature",
                Graph::line(&[
                    (step(1, 0, "Draws the screen and its states"), ""),
                    (step(2, 1, "Compares the drawing with the request"), "s1"),
                    (step(3, 2, "Builds what was checked"), ""),
                    (step(4, 3, "Reads it again and looks for what breaks"), "s3"),
                    (step(5, 4, "Tests it, edge cases included"), "s3"),
                ]),
            ),
            (
                "Quick fix",
                Graph::line(&[
                    (step(1, 2, "Reproduces the bug, then fixes it"), ""),
                    (step(2, 4, "Keeps the bug in a test"), "s1"),
                ]),
            ),
        ] {
            let id = self.free_id("w");
            self.flows.push(Workflow {
                id,
                name: name.into(),
                graph,
                ..Workflow::default()
            });
        }
        Ok(())
    }

    /// Why a work in line cannot start, "" when it can. An agent who left does not hold what it was given.
    pub fn holds(&self, work: &Conversation) -> String {
        let turn = work.job.as_ref().map(|job| job.turn(work.frame.as_ref()));
        let agent = turn.and_then(|who| self.agent(who).ok());
        match agent {
            _ if turn.is_none() => String::new(),
            _ if self.halted => "The factory is paused".into(),
            Some(agent) if !agent.on => format!("{} is paused", agent.name),
            _ => String::new(),
        }
    }

    /// An id nothing ever had.
    fn free_id(&mut self, kind: &str) -> String {
        self.made += 1;
        format!("{kind}{}", self.made)
    }
}

/// Reads only.
const READS: Rights = Rights {
    write: false,
    run: true,
    commit: false,
};
/// Changes files.
const WRITES: Rights = Rights {
    write: true,
    ..READS
};

/// The first team: name, role, portrait, rights, minutes, mission, what shows that it is done.
const STARTERS: [(&str, &str, &str, Rights, u32, &str, &str); 5] = [
    (
        "Iris",
        "Designer",
        "artist-palette",
        WRITES,
        60,
        "Draw the screen and all its states before anyone codes it, in the style the project already has.",
        "Each state that was asked for can be seen.",
    ),
    (
        "Hugo",
        "Checker",
        "clipboard",
        READS,
        30,
        "Compare what is proposed with what was asked.",
        "Each point of the request is covered, or refused with its reason.",
    ),
    (
        "Sam",
        "Developer",
        "hammer-and-wrench",
        WRITES,
        120,
        "Write the smallest change that does what was asked, the way the project already does things.",
        "What was asked works, and what worked before still does.",
    ),
    (
        "Vera",
        "Reviewer",
        "magnifying-glass-tilted-left",
        READS,
        30,
        "Read the change again and look for what breaks.",
        "Each remark names a file and a concrete case.",
    ),
    (
        "Ada",
        "Tests",
        "test-tube",
        WRITES,
        60,
        "Write the missing tests on what just changed, edge cases included, and run them.",
        "The new tests pass, and fail when the change is taken out.",
    ),
];

/// Adds a step. Who only reads can only say yes or no: its no goes to the last one who made something.
fn add(graph: &mut Graph, agents: &[Agent], who: &str, spot: Spot) -> String {
    let writes = |who: &str| {
        let mut agents = agents.iter();
        agents.any(|agent| agent.id == who && agent.may.write)
    };
    let mission = agents.iter().find(|agent| agent.id == who);
    let does = mission.map_or("You approve before it goes on".into(), |agent| {
        shorten(&agent.mission, DOES_WIDTH)
    });
    let id = graph.free_id();
    let mut step = Node::step(&id, who, &does);
    match spot {
        Spot::Link { from, to } => graph.insert(step, &[from], &[to]),
        Spot::Beside { from, x, y } => {
            (step.x, step.y) = (pixel(x), pixel(y));
            graph.branch(step, &from);
        }
        Spot::After { id } if id != END && graph.node(&id).is_some() => {
            let next = graph.next(&id);
            graph.insert(step, &[id], &next);
        }
        Spot::Free { .. } if graph.nodes.len() == 2 => {
            graph.insert(step, &[START.into()], &[END.into()]);
        }
        Spot::Free { x, y } => {
            (step.x, step.y) = (pixel(x), pixel(y));
            graph.nodes.push(step);
        }
        Spot::After { .. } | Spot::Last => {
            let last = graph.prev(END);
            graph.insert(step, &last, &[END.into()]);
        }
    }
    if !writes(who) {
        let before = graph.before(&id);
        let earlier: Vec<&Node> = graph
            .steps()
            .into_iter()
            .filter(|step| before.contains(&step.id))
            .collect();
        let maker = earlier.iter().rfind(|step| writes(&step.who));
        if let Some(maker) = maker.or(earlier.last()).map(|step| step.id.clone()) {
            graph.refuse(&id, &maker);
        }
    }
    id
}

/// A place on the canvas, in whole pixels. Out of range, it stops at the edge.
#[allow(clippy::cast_possible_truncation)]
fn pixel(place: f64) -> i32 {
    place.round().clamp(-1e6, 1e6) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn team() -> Team {
        let mut team = Team::default();
        team.start_up(1.0).unwrap();
        team
    }

    fn who(team: &Team, flow: usize) -> Vec<&str> {
        let steps = team.flows[flow].graph.steps().into_iter();
        steps
            .map(|step| team.agent(&step.who).map_or("me", |agent| &agent.name))
            .collect()
    }

    fn edit(team: &mut Team, edit: Edit) -> String {
        let id = team.flows[1].id.clone();
        team.edit(&id, edit).unwrap()
    }

    #[test]
    fn the_first_team_is_ready_and_waits_for_work() {
        let mut team = team();
        assert!(team.agents.iter().all(|agent| agent.on && agent.ready()));
        assert!(
            team.agents
                .iter()
                .all(|agent| agent.wake == Default::default() && !agent.may.commit)
        );
        assert_eq!(who(&team, 0), ["Iris", "Hugo", "Sam", "Vera", "Ada"]);
        assert!(team.start_up(2.0).is_err());
    }

    #[test]
    fn who_leaves_the_team_leaves_the_workflows_and_its_id_is_not_used_again() {
        let mut team = team();
        let sam = team.agents[2].id.clone();
        team.fire(&sam).unwrap();
        assert_eq!(who(&team, 1), ["Ada"]);
        assert!(team.fire(&sam).is_err());
        let ids: Vec<String> = team.agents.iter().map(|agent| agent.id.clone()).collect();
        let new = team.hire();
        assert!(new != sam && !ids.contains(&new));
        assert!(!team.agent(&new).unwrap().on);
    }

    #[test]
    fn a_reader_is_added_with_its_way_back() {
        let mut team = team();
        let vera = team.agents[3].id.clone();
        let id = edit(
            &mut team,
            Edit::Add {
                who: vera,
                spot: Spot::After { id: "s1".into() },
            },
        );
        assert_eq!(who(&team, 1), ["Sam", "Vera", "Ada"]);
        assert_eq!(team.flows[1].graph.back_of(&id), Some("s1"));
        let me = edit(
            &mut team,
            Edit::Add {
                who: ME.into(),
                spot: Spot::Last,
            },
        );
        assert_eq!(who(&team, 1), ["Sam", "Vera", "Ada", "me"]);
        assert_eq!(team.flows[1].graph.back_of(&me), Some("s2"));
        let flow = team.flows[1].id.clone();
        let nobody = Edit::Add {
            who: "a99".into(),
            spot: Spot::Last,
        };
        assert!(team.edit(&flow, nobody).is_err());
    }

    #[test]
    fn a_step_done_once_never_breaks_the_parts() {
        let mut team = team();
        let flow = team.flows[0].id.clone();
        let each = |id: &str| Edit::Each {
            id: id.into(),
            each: true,
        };
        team.edit(&flow, each("s3")).unwrap();
        let before = team.clone();
        assert_eq!(team.edit(&flow, each("s5")), Err(BROKEN));
        assert_eq!(team, before, "a refusal changes nothing");
        team.edit(&flow, each("s4")).unwrap();
        let between = Edit::Add {
            who: ME.into(),
            spot: Spot::Link {
                from: "s3".into(),
                to: "s4".into(),
            },
        };
        let added = team.edit(&flow, between).unwrap();
        let graph = &team.flow(&flow).unwrap().graph;
        assert!(
            graph.node(&added).unwrap().each,
            "between two of them, it is one"
        );
        let last = Edit::Add {
            who: ME.into(),
            spot: Spot::Last,
        };
        let last = team.edit(&flow, last).unwrap();
        assert!(!team.flow(&flow).unwrap().graph.node(&last).unwrap().each);
        let said = Edit::Frame {
            part: " screen ".into(),
            settle: "x".repeat(999),
        };
        team.edit(&flow, said).unwrap();
        let flow = team.flow(&flow).unwrap();
        assert!(flow.part == "screen" && flow.settle.chars().count() <= SETTLE_WIDTH);
    }

    #[test]
    fn a_workflow_is_drawn_from_nothing() {
        let mut team = team();
        let id = team.draw();
        let sam = team.agents[2].id.clone();
        let add = |spot| Edit::Add {
            who: sam.clone(),
            spot,
        };
        let first = team.edit(&id, add(Spot::Free { x: 9.4, y: -3.0 })).unwrap();
        assert_eq!(who(&team, 2), ["Sam"]);
        let beside = Spot::Beside {
            from: START.into(),
            x: 1.0,
            y: 200.4,
        };
        let second = team.edit(&id, add(beside)).unwrap();
        assert_eq!(team.flow(&id).unwrap().graph.steps().len(), 2);
        let steps = vec![Moved {
            id: first.clone(),
            x: 10.6,
            y: f64::MAX,
        }];
        team.edit(&id, Edit::Move { steps }).unwrap();
        let place = team.flow(&id).unwrap().graph.node(&first).unwrap();
        assert_eq!((place.x, place.y), (11, 1_000_000));
        let gone = Edit::Remove {
            steps: vec![first, START.into()],
            links: Vec::new(),
        };
        team.edit(&id, gone).unwrap();
        assert_eq!(team.flow(&id).unwrap().graph.steps()[0].id, second);
        team.erase(&id).unwrap();
        assert!(team.edit(&id, Edit::Tidy).is_err() && team.erase(&id).is_err());
    }

    #[test]
    fn a_page_writes_its_changes_this_way() {
        for text in [
            r#"{"do": "rename", "name": "x"}"#,
            r#"{"do": "add", "who": "me", "spot": {"at": "link", "from": "a", "to": "b"}}"#,
            r#"{"do": "add", "who": "me", "spot": {"at": "last"}}"#,
            r#"{"do": "remove", "links": [{"from": "a", "to": "b", "back": true}]}"#,
            r#"{"do": "tidy"}"#,
            r#"{"do": "each", "id": "s1", "each": true}"#,
            r#"{"do": "frame", "part": "chapter", "settle": "the tone"}"#,
        ] {
            serde_json::from_str::<Edit>(text).unwrap();
        }
    }
}
