//! The menu of who the user talks to in a session.

use serde::Serialize;

use crate::factory::agent::Agent;
use crate::factory::team::Team;
use crate::host;
use crate::mind::Known;

/// Who there is to talk to.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Hosts {
    /// The session's own agent, and those that come with Fennec.
    pub ready: Vec<Host>,
    /// Those of the user, once they have a mission.
    pub team: Vec<Host>,
}

/// Someone to talk to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Host {
    /// What is sent back.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it does, and the model it brings when it has one.
    pub about: String,
    /// Its portrait.
    pub face: String,
    /// The colour behind it.
    pub hue: usize,
    /// The model it brings, "" for the one of the session.
    pub model: String,
    /// It is chosen.
    pub on: bool,
}

impl Hosts {
    /// Reads them from a team, `chosen` being the one that answers.
    pub fn of(chosen: &str, team: &Team, known: &[Known]) -> Self {
        let line = |agent: &Agent| Host::of(agent, chosen, known);
        let mut ready = vec![Host::own(chosen)];
        ready.extend(host::ready().map(|agent| line(&agent)));
        let team = team.agents.iter();
        let team = team.filter(|agent| !agent.mission.trim().is_empty());
        Self {
            ready,
            team: team.map(line).collect(),
        }
    }
}

impl Host {
    /// Who answers now, `None` for the session's own agent.
    pub fn now(host: Option<&Agent>, known: &[Known]) -> Self {
        host.map_or_else(
            || Self::own(host::OWN),
            |agent| Self::of(agent, &agent.id, known),
        )
    }

    /// The session's own agent.
    fn own(chosen: &str) -> Self {
        Self {
            id: host::OWN.into(),
            name: "Build".into(),
            about: "does what you ask".into(),
            face: "fox".into(),
            hue: 4,
            model: String::new(),
            on: chosen == host::OWN,
        }
    }

    /// Any other.
    fn of(agent: &Agent, chosen: &str, known: &[Known]) -> Self {
        let about = match host::about(&agent.id) {
            "" => agent.role.as_str(),
            about => about,
        };
        let model = known.iter().find(|one| one.id == agent.mind.model);
        let model = model.map_or_else(String::new, Known::title);
        let parts = [about, model.as_str()].into_iter();
        let parts: Vec<_> = parts.filter(|part| !part.is_empty()).collect();
        Self {
            id: agent.id.clone(),
            name: agent.name.clone(),
            about: parts.join(", with "),
            face: agent.face.clone(),
            hue: agent.hue,
            model,
            on: chosen == agent.id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mind::Mind;

    #[test]
    fn those_with_a_mission_are_offered_and_one_who_left_still_shows() {
        let agent = |id: &str, mission: &str| Agent {
            id: id.into(),
            name: id.to_uppercase(),
            role: "Reviewer".into(),
            mission: mission.into(),
            mind: Mind {
                model: "big".into(),
                ..Mind::default()
            },
            ..Agent::default()
        };
        let mut team = Team::default();
        team.agents = vec![agent("a1", "review"), agent("a2", " ")];
        let known = [Known {
            id: "big".into(),
            label: "Big".into(),
            ..Known::default()
        }];
        let names = |hosts: &[Host]| -> Vec<String> {
            let line = |one: &Host| format!("{}{}", one.name, if one.on { " *" } else { "" });
            hosts.iter().map(line).collect()
        };
        let hosts = Hosts::of("", &team, &known);
        assert_eq!(names(&hosts.ready), ["Build *", "Plan", "Ask"]);
        assert_eq!(names(&hosts.team), ["A1"]);
        let vera = &hosts.team[0];
        assert_eq!(
            (vera.model.as_str(), vera.about.as_str()),
            ("Big", "Reviewer, with Big")
        );
        let left = Host::now(Some(&agent("a9", "gone")), &known);
        assert_eq!((left.name.as_str(), left.on), ("A9", true));
        assert!(!Hosts::of("a9", &team, &known).ready[0].on);
    }
}
