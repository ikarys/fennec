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
    /// What happens to the machine when it is used, "" for nothing.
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
            .map(|one| Pick::new(&one.id, &one.label, chosen == Some(one)))
            .collect();
        if !known.is_empty() && open {
            models.insert(0, Pick::new("", "The one already loaded", chosen.is_none()));
        } else if !known.is_empty() && chosen.is_none() {
            models.insert(0, Pick::new("", "No model loaded", true));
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

/// What using a model does to the others.
fn note(model: &Known) -> String {
    match model.stops.as_slice() {
        _ if model.up => String::new(),
        [] => format!("{} is not loaded: it loads first.", model.label),
        [one] => format!("{} is not loaded: loading it stops {one}.", model.label),
        [some @ .., last] => format!(
            "{} is not loaded: loading it stops {} and {last}.",
            model.label,
            some.join(", ")
        ),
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
        assert_eq!(
            view.note,
            "Glimmer is not loaded: loading it stops Qwen4 and FLUX."
        );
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
    fn what_cannot_be_told_is_said() {
        let mut known = two();
        known[1].up = false;
        known[0].efforts.levels.clear();
        let view = MindView::of_session(&Mind::default(), &known);
        assert_eq!(view.models[0].label, "No model loaded");
        assert!(view.efforts.is_empty());
        let view = MindView::of_session(&mind("glimmer", ""), &known);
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
