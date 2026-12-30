//! The settings of the skills: where each one comes from, and whether the agent is told of it.

use serde::Serialize;

use crate::skill::{Skill, listing};
use crate::text::kilo;

/// The skills of one place: the user's, or a project's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillGroup {
    /// The folder of the project, "" for the ones that serve in all of them.
    pub project: String,
    /// The place, in words.
    pub label: String,
    /// How many are on, and what they cost.
    pub note: String,
    /// Its skills, by name.
    pub skills: Vec<SkillLine>,
}

/// A skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillLine {
    /// The name it is called by.
    pub name: String,
    /// What it does.
    pub what: String,
    /// Where its file is, made to be shown.
    pub path: String,
    /// The agent is told of it.
    pub on: bool,
}

impl SkillGroup {
    /// The group of a project, "" for the user's own. Each skill comes with whether the agent is told of it.
    pub fn of(project: String, skills: Vec<(Skill, bool)>) -> Self {
        let told: Vec<Skill> = skills
            .iter()
            .filter(|(_, on)| *on)
            .map(|(skill, _)| skill.clone())
            .collect();
        // Four characters for a token, near enough to choose by.
        let tokens = listing(&told).chars().count().div_ceil(4);
        Self {
            label: if project.is_empty() {
                "All your projects".into()
            } else {
                project.clone()
            },
            note: match told.len() {
                0 => "None is told to the agent".into(),
                on => format!(
                    "{} of {} on: about {} tokens in every request",
                    on,
                    skills.len(),
                    kilo(tokens as u64)
                ),
            },
            project,
            skills: skills
                .into_iter()
                .map(|(skill, on)| SkillLine {
                    name: skill.name,
                    what: skill.what,
                    path: skill.path,
                    on,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Scope;

    #[test]
    fn a_group_says_what_its_skills_cost() {
        let skill =
            |name: &str| Skill::read(name, "Do it well.", Scope::User, String::new()).unwrap();
        let group = SkillGroup::of(
            String::new(),
            vec![(skill("adr"), true), (skill("fix"), false)],
        );
        assert_eq!(group.label, "All your projects");
        assert_eq!(group.note, "1 of 2 on: about 5 tokens in every request");
        assert_eq!((group.skills[0].on, group.skills[1].on), (true, false));
        let off = SkillGroup::of("~/shop".into(), vec![(skill("fix"), false)]);
        assert_eq!(
            (off.label.as_str(), off.note.as_str()),
            ("~/shop", "None is told to the agent")
        );
    }
}
