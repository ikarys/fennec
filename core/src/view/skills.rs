//! The settings of the skills: where each one comes from, and whether the agent is told of it.

use serde::Serialize;

use crate::skill::{Skill, listing};
use crate::text::kilo;

/// The skills that can be used in one place, and the other places.
#[derive(Debug, Serialize)]
pub struct SkillsView {
    /// All the projects at once, then each one.
    pub places: Vec<SkillPlace>,
    /// The one that is looked at.
    pub group: SkillGroup,
}

/// Where skills are used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillPlace {
    /// The folder of the project, as the user reads it. "" for all of them.
    pub project: String,
    /// In words.
    pub label: String,
}

impl SkillPlace {
    /// The place of a project, "" for all of them.
    pub fn of(project: String) -> Self {
        let label = if project.is_empty() {
            "All your projects".into()
        } else {
            project.clone()
        };
        Self { project, label }
    }
}

/// The skills that can be used in one place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillGroup {
    /// The folder of the project, "" for what holds in all of them.
    pub project: String,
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
    /// Where it is not so, "" when it is so everywhere.
    pub except: String,
}

/// A skill, as it stands in a place.
#[derive(Debug, Clone)]
pub struct Stands {
    /// Which one.
    pub skill: Skill,
    /// The agent is told of it there.
    pub on: bool,
    /// The projects where it is not so, as the user reads them.
    pub but: Vec<String>,
}

impl SkillGroup {
    /// The group of a project, "" for what holds in all of them.
    pub fn of(project: String, skills: Vec<Stands>) -> Self {
        let told: Vec<Skill> = skills
            .iter()
            .filter(|one| one.on)
            .map(|one| one.skill.clone())
            .collect();
        // Four characters for a token, near enough to choose by.
        let tokens = listing(&told).chars().count().div_ceil(4);
        Self {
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
                .map(|Stands { skill, on, but }| SkillLine {
                    except: match but.as_slice() {
                        [] => String::new(),
                        but => format!("{} in {}", if on { "off" } else { "on" }, but.join(", ")),
                    },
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
        let one = |name: &str, on: bool, but: &[&str]| Stands {
            skill: Skill::read(name, "Do it well.", Scope::User, String::new()).unwrap(),
            on,
            but: but.iter().map(|&one| one.into()).collect(),
        };
        let skills = vec![one("adr", true, &[]), one("fix", false, &["~/shop"])];
        let group = SkillGroup::of(String::new(), skills);
        assert_eq!(group.note, "1 of 2 on: about 5 tokens in every request");
        assert_eq!((group.skills[0].on, group.skills[1].on), (true, false));
        assert_eq!(group.skills[0].except, "");
        assert_eq!(group.skills[1].except, "on in ~/shop");
        let off = SkillGroup::of("~/shop".into(), vec![one("fix", false, &[])]);
        assert_eq!(off.note, "None is told to the agent");
        assert_eq!(SkillPlace::of(String::new()).label, "All your projects");
    }
}
