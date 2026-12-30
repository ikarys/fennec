//! The standing rules the model is given.

use fennec_core::prompts;
use fennec_core::skill::{self, Skill};

use crate::engine::model::Model;
use crate::engine::sandbox::Sandbox;
use crate::workspace::guide;

/// The rules, with what is true of this model and of this machine, then the skills it can read and what the user asks
/// for in this project.
pub fn standing(model: &Model, sandbox: &Sandbox, guide: Option<&str>, skills: &[Skill]) -> String {
    let Model { url, id } = model;
    let mut rules = prompts::fill(
        prompts::RULES,
        &[("url", url), ("model", id), ("props", &model.props_url())],
    );
    if sandbox.has_browser() {
        rules += prompts::LOOK_RULES;
    }
    if !skills.is_empty() {
        let listed = skill::listing(skills);
        rules += &prompts::fill(
            prompts::SKILLS,
            &[("root", skill::ROOT), ("skills", &listed)],
        );
    }
    if let Some(guide) = guide {
        rules += &prompts::fill(prompts::GUIDE, &[("path", guide::PATH), ("guide", guide)]);
    }
    rules
}

#[cfg(test)]
mod tests {
    use fennec_core::command::Scope;

    use super::*;

    #[test]
    fn the_skills_are_told_by_one_line_each_and_only_when_there_are_some() {
        let home = tempfile::tempdir().unwrap();
        let sandbox = Sandbox::new(home.path()).unwrap();
        let model = Model {
            url: "http://127.0.0.1:9/v1".into(),
            id: "qwen".into(),
        };
        let file = "---\ndescription: Write a decision record\n---\nSteps.";
        let skill = Skill::read("adr", file, Scope::User, "~/x".into()).unwrap();
        let with = standing(&model, &sandbox, None, &[skill]);
        assert!(
            with.contains("- adr: Write a decision record") && with.contains("/opt/skills/NAME")
        );
        assert!(!with.contains("Steps."));
        assert!(!standing(&model, &sandbox, None, &[]).contains("<skills>"));
    }

    #[test]
    fn the_instructions_of_the_project_come_last() {
        let home = tempfile::tempdir().unwrap();
        let sandbox = Sandbox::new(home.path()).unwrap();
        let model = Model {
            url: "http://127.0.0.1:9/v1".into(),
            id: "qwen".into(),
        };
        let without = standing(&model, &sandbox, None, &[]);
        let with = standing(&model, &sandbox, Some("Use tabs, never <<url>>."), &[]);
        let added = with.strip_prefix(&without).unwrap();
        assert!(added.contains("in AGENTS.md") && added.contains("Use tabs, never <<url>>."));
    }
}
