//! Who does a plan, when a team will: said with the plan, before the user approves it.

use serde::Serialize;

use crate::factory::agent::Agent;
use crate::factory::graph::Node;
use crate::factory::team::Workflow;
use crate::plan::Task;
use crate::text::plural;
use crate::view::canvas::Face;

/// The team of a plan.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Crew<'a> {
    /// The workflow it follows.
    pub flow: &'a str,
    /// How many parts there are, and whether they need each other. "" for a work in one piece.
    pub parts: String,
    /// Who works, the first first.
    pub legs: Vec<Leg<'a>>,
}

/// Steps that go together: one done once, or all those done for each part.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Leg<'a> {
    /// How many times they are done, 0 for a step done once.
    pub times: usize,
    /// Who does each.
    pub hands: Vec<Doer<'a>>,
}

/// Who does a step.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Doer<'a> {
    /// Who.
    pub face: Face,
    /// What they do.
    pub does: &'a str,
}

impl<'a> Crew<'a> {
    /// The team that follows this workflow to make these parts.
    pub fn of(flow: &'a Workflow, agents: &[Agent], parts: &[Task]) -> Self {
        let mut legs: Vec<Leg<'a>> = Vec::new();
        for step in flow.graph.steps() {
            let doer = doer(step, agents);
            match legs.last_mut() {
                Some(leg) if step.each && leg.times > 0 => leg.hands.push(doer),
                _ => legs.push(Leg {
                    times: if step.each { parts.len() } else { 0 },
                    hands: vec![doer],
                }),
            }
        }
        let alone = |part: &&Task| part.after.is_empty();
        let order = match parts.iter().filter(alone).count() {
            all if all == parts.len() => "each on its own",
            1 => "one after the other",
            _ => "some after others",
        };
        Self {
            flow: &flow.name,
            parts: if parts.is_empty() {
                String::new()
            } else {
                format!("{}, {order}", plural(parts.len(), flow.part_name()))
            },
            legs,
        }
    }
}

/// Who does this step.
fn doer<'a>(step: &'a Node, agents: &[Agent]) -> Doer<'a> {
    Doer {
        face: Face::find(agents, &step.who),
        does: &step.does,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::factory::team::Team;

    #[test]
    fn the_steps_done_for_each_part_go_together() {
        let mut team = Team::default();
        let id = team.add_ready("image-series", 0.0).unwrap();
        let flow = team.flow(&id).unwrap();
        let part = |after: &[&str]| Task {
            after: after.iter().map(|id| (*id).into()).collect(),
            ..Task::default()
        };
        let crew = Crew::of(flow, &team.agents, &[part(&[]), part(&[])]);
        assert_eq!(crew.parts, "2 pictures, each on its own");
        let legs = crew.legs.iter().map(|leg| {
            let names = leg.hands.iter().map(|hand| hand.face.name.as_str());
            (leg.times, names.collect::<Vec<_>>())
        });
        assert_eq!(
            legs.collect::<Vec<_>>(),
            [
                (0, vec!["Nora"]),
                (0, vec!["You"]),
                (2, vec!["Nora", "Otto"])
            ]
        );
        let order = |parts: &[Task]| Crew::of(flow, &team.agents, parts).parts;
        assert_eq!(
            order(&[part(&[]), part(&["a"])]),
            "2 pictures, one after the other"
        );
        assert_eq!(
            order(&[part(&[]), part(&[]), part(&["a"])]),
            "3 pictures, some after others"
        );
        assert_eq!(order(&[]), "");
    }
}
