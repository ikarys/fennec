//! Who a session can hand its work to, besides its own agent.

use serde::Serialize;

use crate::factory::starters::Ready;
use crate::factory::team::{Team, Workflow};
use crate::text::plural;

/// The workflows of the menu.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Launch<'a> {
    /// Those of the user.
    pub flows: Vec<Way<'a>>,
    /// Those they can add at once.
    pub ready: Vec<Way<'a>>,
}

/// A line of the menu.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Way<'a> {
    /// What is sent back.
    pub id: &'a str,
    /// Its name.
    pub name: &'a str,
    /// Its size, or what adding it does.
    pub about: String,
}

impl<'a> Launch<'a> {
    /// Reads them from a team. A workflow without a step leads nowhere.
    pub fn of(team: &'a Team) -> Self {
        let own = |flow: &'a Workflow| Way {
            id: &flow.id,
            name: &flow.name,
            about: plural(flow.graph.steps().len(), "step"),
        };
        let ready = |one: &'static Ready| Way {
            id: one.id,
            name: one.name,
            about: match one.hires(team) {
                0 => "with the agents you have".into(),
                missing => format!("hires {}", plural(missing, "agent")),
            },
        };
        let flows = team.flows.iter();
        Self {
            flows: flows
                .filter(|flow| !flow.graph.steps().is_empty())
                .map(own)
                .collect(),
            ready: team.ready().map(ready).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workflow_that_is_ready_says_who_it_hires_until_it_is_added() {
        let mut team = Team::default();
        team.draw();
        team.add_ready("feature", 0.0).unwrap();
        let launch = Launch::of(&team);
        let names = |ways: &[Way<'_>]| -> Vec<String> {
            let line = |way: &Way<'_>| format!("{}: {}", way.name, way.about);
            ways.iter().map(line).collect()
        };
        assert_eq!(names(&launch.flows), ["Feature: 5 steps"]);
        assert_eq!(
            names(&launch.ready),
            [
                "Quick fix: with the agents you have",
                "Long text: hires 2 agents",
                "Image series: hires 2 agents"
            ]
        );
    }
}
