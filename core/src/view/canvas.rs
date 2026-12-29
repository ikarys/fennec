//! A workflow drawn: its steps at their place, who does each, and the links that may be added.

use serde::Serialize;

use crate::factory::agent::Agent;
use crate::factory::graph::{Edge, Graph, ME, Node, START};
use crate::factory::job::Job;
use crate::plan::Frame;
use crate::view::progress::Mark;

/// Someone who takes part, as everyone sees them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Face {
    /// The agent, `ME` for the user.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it is on the team.
    pub role: String,
    /// Its portrait, `ME` for the user, "" for somebody who left.
    pub face: String,
    /// The colour behind it.
    pub hue: usize,
}

impl Face {
    /// The portrait of an agent.
    pub fn of(agent: &Agent) -> Self {
        Self {
            id: agent.id.clone(),
            name: agent.name.clone(),
            role: agent.role.clone(),
            face: agent.face.clone(),
            hue: agent.hue,
        }
    }

    /// The portrait of someone, looked for among `agents`.
    pub fn find(agents: &[Agent], who: &str) -> Self {
        if who == ME {
            return Self {
                id: ME.into(),
                name: "You".into(),
                role: "Your approval".into(),
                face: ME.into(),
                hue: 0,
            };
        }
        let agent = agents.iter().find(|agent| agent.id == who);
        agent.map_or_else(
            || Self {
                name: "Somebody".into(),
                role: "Left the team".into(),
                ..Self::default()
            },
            Self::of,
        )
    }
}

/// A step on the canvas.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Step {
    /// Its id, place, and what it does.
    #[serde(flatten)]
    pub node: Node,
    /// Its width.
    pub wide: i32,
    /// Its height.
    pub tall: i32,
    /// Who does it. `None` for the two ends.
    pub face: Option<Face>,
    /// Why it never runs, "" when it does.
    pub loose: &'static str,
    /// The steps it may hand its work to.
    pub onward: Vec<String>,
    /// The steps it may send back what it refuses to.
    pub back: Vec<String>,
    /// How far it is, in a work.
    pub mark: Option<Mark>,
}

/// A link on the canvas.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Link<'a> {
    /// What it links.
    #[serde(flatten)]
    pub edge: &'a Edge,
    /// How many times a work went that way. What is to do again no longer counts, a refusal always does.
    pub taken: usize,
}

/// A whole workflow.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Canvas<'a> {
    /// The steps, and the two ends.
    pub steps: Vec<Step>,
    /// The links.
    pub links: Vec<Link<'a>>,
}

impl<'a> Canvas<'a> {
    /// Draws a workflow, with what may be changed in it.
    pub fn of(graph: &'a Graph, agents: &[Agent]) -> Self {
        let fitting = |from: &str, back| {
            let to = graph.nodes.iter().map(|node| &node.id);
            to.filter(|to| graph.fits(from, to, back))
                .cloned()
                .collect()
        };
        let step = |node: &Node| Step {
            wide: node.size().0,
            tall: node.size().1,
            face: (!node.who.is_empty()).then(|| Face::find(agents, &node.who)),
            loose: graph.loose(&node.id),
            onward: fitting(&node.id, false),
            back: fitting(&node.id, true),
            mark: None,
            node: node.clone(),
        };
        Self {
            steps: graph.nodes.iter().map(step).collect(),
            links: graph
                .edges
                .iter()
                .map(|edge| Link { edge, taken: 0 })
                .collect(),
        }
    }

    /// Draws how far a work is. Nothing can be changed there.
    pub fn live(graph: &'a Graph, job: &Job, frame: Option<&Frame>, works: bool) -> Self {
        let mut canvas = Self::of(graph, &job.team);
        let now = frame.filter(|_| works);
        let now = now.and_then(|frame| frame.tasks.get(frame.current()?));
        canvas.steps.retain(|step| step.loose.is_empty());
        for step in &mut canvas.steps {
            (step.onward, step.back) = (Vec::new(), Vec::new());
            let task = frame.and_then(|frame| frame.task(&step.node.id));
            step.mark = task.map(|task| match now {
                Some(now) if now.id == task.id => Mark::Now,
                _ => Mark::of(task.status),
            });
        }
        let Self { steps, links } = &mut canvas;
        let step = |id: &str| steps.iter().find(|step| step.node.id == id);
        links.retain(|link| step(&link.edge.from).is_some() && step(&link.edge.to).is_some());
        for Link { edge, taken } in links {
            *taken = if edge.back {
                let refused = job.trail.iter().filter(|pass| !pass.ok);
                refused.filter(|pass| pass.step == edge.from).count()
            } else {
                let done = step(&edge.from).is_some_and(|step| step.mark == Some(Mark::Done));
                usize::from(done || edge.from == START)
            };
        }
        canvas
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::factory::team::Team;

    #[test]
    fn a_step_says_where_its_links_may_go() {
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        let canvas = Canvas::of(&team.flows[1].graph, &team.agents);
        let step = |id: &str| canvas.steps.iter().find(|step| step.node.id == id).unwrap();
        assert_eq!(step("s1").face.as_ref().unwrap().name, "Sam");
        assert_eq!(step("s1").onward, ["end"]);
        assert_eq!(step("s2").back, ["s1"]);
        assert!(step("start").face.is_none() && step("start").back.is_empty());
        let drawn = serde_json::to_value(step("s1")).unwrap();
        assert_eq!((&drawn["id"], &drawn["wide"]), (&"s1".into(), &154.into()));
    }

    #[test]
    fn somebody_who_left_still_has_a_place() {
        assert_eq!(Face::find(&[], "a9").role, "Left the team");
        assert_eq!(Face::find(&[], ME).name, "You");
    }
}
