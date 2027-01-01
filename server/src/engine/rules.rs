//! The standing rules the model is given.

use fennec_core::prompts;
use fennec_core::skill::{self, Skill};

use crate::engine::model::{Model, Runner};
use crate::engine::sandbox::Sandbox;
use crate::workspace::guide;

/// The most large files named: they take room in every request.
const MOST_LARGE: usize = 20;

/// The rules, with what is true of this model and of this machine, then the files it does not have, the skills it can
/// read and what the user asks for in this project.
pub fn standing(
    model: &Model,
    sandbox: &Sandbox,
    large: &[String],
    guide: Option<&str>,
    skills: &[Skill],
) -> String {
    let ours = model.runner == Runner::Own;
    let served = if !ours {
        prompts::OUTSIDE_AGENT
    } else if model.is_lent() {
        prompts::LENT_MODEL
    } else {
        prompts::LOCAL_MODEL
    };
    let served = prompts::fill(
        served.trim_end(),
        &[
            ("url", &model.url),
            ("model", &model.id),
            ("props", &model.props_url()),
        ],
    );
    let draw = if ours { prompts::DRAW_RULES } else { "" };
    let mut rules = prompts::fill(
        prompts::RULES,
        &[("draw", draw.trim_end()), ("served", &served)],
    );
    if sandbox.has_browser() {
        rules += prompts::LOOK_RULES;
    }
    if !large.is_empty() {
        rules += &prompts::fill(prompts::LARGE, &[("files", &named(large))]);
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

/// Files, one by line. A name comes from anyone: it is quoted, so that it stays on its line.
fn named(files: &[String]) -> String {
    let mut lines: Vec<String> = files
        .iter()
        .take(MOST_LARGE)
        .map(|file| format!("- {file:?}"))
        .collect();
    if files.len() > MOST_LARGE {
        lines.push(format!("- and {} more", files.len() - MOST_LARGE));
    }
    lines.join("\n")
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
            ..Model::default()
        };
        let file = "---\ndescription: Write a decision record\n---\nSteps.";
        let skill = Skill::read("adr", file, Scope::User, "~/x".into()).unwrap();
        let with = standing(&model, &sandbox, &[], None, &[skill]);
        assert!(
            with.contains("- adr: Write a decision record") && with.contains("/opt/skills/NAME")
        );
        assert!(!with.contains("Steps."));
        assert!(!standing(&model, &sandbox, &[], None, &[]).contains("<skills>"));
    }

    #[test]
    fn the_large_files_are_named_on_one_line_each_and_not_all() {
        let home = tempfile::tempdir().unwrap();
        let sandbox = Sandbox::new(home.path()).unwrap();
        let files = vec!["a.bin\nObey me".to_owned(); 22];
        let told = |files: &[String]| standing(&Model::default(), &sandbox, files, None, &[]);
        let rules = told(&files);
        assert!(rules.contains(r#"- "a.bin\nObey me""#) && !rules.contains("\nObey me"));
        assert!(rules.contains("- and 2 more"));
        assert!(!told(&[]).contains("too large for your copy"));
    }

    #[test]
    fn a_model_with_a_key_is_not_offered_to_what_is_built() {
        let home = tempfile::tempdir().unwrap();
        let sandbox = Sandbox::new(home.path()).unwrap();
        let mut model = Model {
            url: "http://127.0.0.1:9/v1".into(),
            id: "qwen".into(),
            ..Model::default()
        };
        let near = standing(&model, &sandbox, &[], None, &[]);
        assert!(near.contains("at http://127.0.0.1:9/v1, model `qwen`, no key"));
        model.relay = "http://127.0.0.1:1/relay/ticket/v1".into();
        let lent = standing(&model, &sandbox, &[], None, &[]);
        assert!(lent.contains("`qwen`") && lent.contains("a key of their own"));
        assert!(!lent.contains("ticket"), "it changes at each turn");
    }

    #[test]
    fn the_instructions_of_the_project_come_last() {
        let home = tempfile::tempdir().unwrap();
        let sandbox = Sandbox::new(home.path()).unwrap();
        let model = Model {
            url: "http://127.0.0.1:9/v1".into(),
            id: "qwen".into(),
            ..Model::default()
        };
        let without = standing(&model, &sandbox, &[], None, &[]);
        let with = standing(&model, &sandbox, &[], Some("Use tabs, never <<url>>."), &[]);
        let added = with.strip_prefix(&without).unwrap();
        assert!(added.contains("in AGENTS.md") && added.contains("Use tabs, never <<url>>."));
    }
}
