//! The two menus that say who answers: the model, and how long it thinks.

use serde::Serialize;

use crate::mind::{Known, Mind};
use crate::view::pick::Pick;

/// What there is to choose from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct MindView {
    /// The models. Empty when nothing answers.
    pub models: Vec<Pick>,
    /// What the chosen model accepts. Empty when it has no such setting.
    pub efforts: Vec<Pick>,
    /// What is waited for before it answers, "" for nothing.
    pub note: String,
}

impl MindView {
    /// The menus of a session: they show what will answer, chosen or not.
    pub fn of_session(mind: &Mind, known: &[Known]) -> Self {
        Self::of(mind, known, false)
    }

    /// The menus of an agent: it can be left without a choice, whatever is loaded.
    pub fn of_agent(mind: &Mind, known: &[Known]) -> Self {
        Self::of(mind, known, true)
    }

    /// Both. `open`: no choice is a choice, with a line of its own.
    fn of(mind: &Mind, known: &[Known], open: bool) -> Self {
        let model = mind.of(known);
        let chosen = model.filter(|model| !open || model.id == mind.model);
        let mut models: Vec<Pick> = known
            .iter()
            .filter(|one| !one.hidden || chosen == Some(one))
            .map(|one| Pick::new(&one.id, one.title(), chosen == Some(one)))
            .collect();
        if !known.is_empty() && open {
            models.insert(0, Pick::new("", "The one already loaded", chosen.is_none()));
        } else if !models.is_empty() && chosen.is_none() {
            // Only models of the Internet are left: none of them is taken without being asked for.
            models.insert(0, Pick::new("", "Pick a model", true));
        }
        Self {
            models,
            efforts: model.map_or_else(Vec::new, |model| efforts(mind, model, open)),
            note: chosen.map_or_else(String::new, note),
        }
    }
}

/// The efforts a model accepts, and the one it will use.
fn efforts(mind: &Mind, model: &Known, open: bool) -> Vec<Pick> {
    let (levels, usual) = (&model.efforts.levels, &model.efforts.usual);
    if levels.is_empty() {
        // Only a loaded model can tell.
        let unknown = (!model.up).then(|| Pick::new("", "known once loaded", true));
        return unknown.into_iter().collect();
    }
    let asked = match mind.effort_for(&model.efforts) {
        "" if !open => usual,
        asked => asked,
    };
    let mut picks: Vec<Pick> = levels
        .iter()
        .map(|level| Pick::new(level, level, level == asked))
        .collect();
    if open || asked.is_empty() {
        picks.insert(0, Pick::new("", "usual", asked.is_empty()));
    }
    picks
}

/// Why a model cannot answer when only the user can change it.
pub fn locked(model: &Known) -> String {
    format!(
        "{} cannot work now: log in to it again in Settings, under Models.",
        model.from
    )
}

/// What is waited for before a model answers.
fn note(model: &Known) -> String {
    if model.up {
        String::new()
    } else if model.locked {
        locked(model)
    } else {
        format!("{} is not loaded: it loads first.", model.label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mind::tests::two;

    fn mind(model: &str, effort: &str) -> Mind {
        Mind {
            model: model.into(),
            effort: effort.into(),
        }
    }

    /// The values offered, the chosen one between brackets.
    fn told(picks: &[Pick]) -> String {
        let one = |pick: &Pick| match pick.on {
            true => format!("[{}]", pick.value),
            false => pick.value.clone(),
        };
        picks.iter().map(one).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_session_shows_what_will_answer() {
        let view = MindView::of_session(&Mind::default(), &two());
        assert_eq!(told(&view.models), "glimmer [qwen]");
        assert_eq!(told(&view.efforts), "off low [high] xhigh");
        assert_eq!(view.note, "");
        let view = MindView::of_session(&mind("glimmer", "medium"), &two());
        assert_eq!(told(&view.models), "[glimmer] qwen");
        assert_eq!(told(&view.efforts), "low [medium] high xhigh");
        assert_eq!(view.note, "Glimmer is not loaded: it loads first.");
        let mut agents = two();
        (agents[0].locked, agents[0].from) = (true, "Helper".into());
        let view = MindView::of_session(&mind("glimmer", ""), &agents);
        assert!(view.note.starts_with("Helper cannot work now"));
    }

    #[test]
    fn an_agent_can_be_left_without_a_choice() {
        let view = MindView::of_agent(&Mind::default(), &two());
        assert_eq!(told(&view.models), "[] glimmer qwen");
        assert_eq!(told(&view.efforts), "[] off low high xhigh");
        let view = MindView::of_agent(&mind("qwen", "xhigh"), &two());
        assert_eq!(told(&view.models), " glimmer [qwen]");
        assert_eq!(told(&view.efforts), " off low high [xhigh]");
    }

    #[test]
    fn a_model_of_the_internet_waits_to_be_picked() {
        let mut known = two();
        known.remove(0);
        (known[0].away, known[0].from) = (true, "OpenRouter".into());
        let view = MindView::of_session(&Mind::default(), &known);
        assert_eq!(told(&view.models), "[] qwen");
        assert_eq!(view.models[0].label, "Pick a model");
        assert_eq!(view.models[1].label, "Qwen4 · OpenRouter");
        assert!(view.efforts.is_empty());
        let view = MindView::of_session(&mind("qwen", ""), &known);
        assert_eq!(told(&view.models), "[qwen]");
    }

    #[test]
    fn what_cannot_be_told_is_said() {
        let mut known = two();
        known[1].up = false;
        known[0].efforts.levels.clear();
        let view = MindView::of_session(&Mind::default(), &known);
        assert_eq!(told(&view.models), "[glimmer] qwen", "the first one loads");
        assert_eq!(view.efforts[0].label, "known once loaded");
        known[1].up = true;
        known[1].efforts.usual.clear();
        let view = MindView::of_session(&Mind::default(), &known);
        assert_eq!(told(&view.efforts), "[] off low high xhigh");
        assert_eq!(
            MindView::of_agent(&Mind::default(), &[]),
            MindView::default()
        );
    }
}
