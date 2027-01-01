//! The menus that say who answers: the agent, its model, and how long it thinks.

use serde::Serialize;

use crate::mind::{Known, Mind};
use crate::view::pick::Pick;

/// What there is to choose from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct MindView {
    /// What is chosen, in one line: the agent unless it is Fennec, the model, and the effort when the user set one.
    pub told: String,
    /// The agents, each one by the model it starts with. Empty when there is only Fennec.
    pub agents: Vec<Pick>,
    /// The models of the chosen agent. Empty when nothing answers.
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

    /// The menus of who makes a task ready: every model in one list, after the one of new sessions, which brings its own
    /// effort.
    pub fn of_refine(mind: &Mind, known: &[Known]) -> Self {
        let chosen = known.iter().find(|one| one.id == mind.model);
        let mut models = vec![Pick::new(
            "",
            "The one of new sessions",
            mind.model.is_empty(),
        )];
        let offered = known
            .iter()
            .filter(|one| !one.hidden || chosen == Some(one));
        models.extend(offered.map(|one| {
            let name = match one.worker() {
                "" => one.title(),
                worker => format!("{} · {worker}", one.title()),
            };
            Pick::new(&one.id, name, chosen == Some(one))
        }));
        if chosen.is_none() && !mind.model.is_empty() {
            let gone = format!("{} (not there now)", mind.model);
            models.push(Pick::new(&mind.model, gone, true));
        }
        Self {
            models,
            efforts: chosen.map_or_else(Vec::new, |model| efforts(mind, model, true)),
            note: chosen.map_or_else(String::new, note),
            ..Self::default()
        }
    }

    /// All of them. `open`: no choice is a choice, with a line of its own.
    fn of(mind: &Mind, known: &[Known], open: bool) -> Self {
        let model = mind.of(known);
        let chosen = model.filter(|model| !open || model.id == mind.model);
        let worker = chosen.map_or("", Known::worker);
        let mut models: Vec<Pick> = known
            .iter()
            .filter(|one| one.worker() == worker)
            .filter(|one| !one.hidden || chosen == Some(one))
            .map(|one| Pick::new(&one.id, one.title(), chosen == Some(one)))
            .collect();
        if !known.is_empty() && open && worker.is_empty() {
            models.insert(0, Pick::new("", "The one already loaded", chosen.is_none()));
        } else if !models.is_empty() && chosen.is_none() {
            // Only models of the Internet are left: none of them is taken without being asked for.
            models.insert(0, Pick::new("", "Pick a model", true));
        }
        let now = models.iter().find(|pick| pick.on);
        let effort = model.map_or("", |model| mind.effort_for(&model.efforts));
        let told = [worker, now.map_or("", |pick| &pick.label), effort];
        let told = told.into_iter().filter(|part| !part.is_empty());
        Self {
            told: told.collect::<Vec<_>>().join(" · "),
            agents: agents(known, worker),
            models,
            efforts: model.map_or_else(Vec::new, |model| efforts(mind, model, open)),
            note: chosen.map_or_else(String::new, note),
        }
    }
}

/// Who can work: Fennec, and the agents that have a model to offer. `worker`: the one that does, "" for Fennec.
fn agents(known: &[Known], worker: &str) -> Vec<Pick> {
    let mut picks = vec![Pick::new("", "Fennec", worker.is_empty())];
    for one in known.iter().filter(|one| one.agent) {
        let on = one.from == worker;
        if (on || !one.hidden) && picks.iter().all(|pick| pick.label != one.from) {
            picks.push(Pick::new(&one.id, &one.from, on));
        }
    }
    if picks.len() == 1 { Vec::new() } else { picks }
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
    // When nobody knows which one is usual, it stays the only way back to it.
    if open || usual.is_empty() {
        picks.insert(0, Pick::new("", "usual", asked.is_empty()));
    }
    picks
}

/// Why a model cannot answer when only the user can change it.
pub fn locked(model: &Known) -> String {
    format!(
        "{} cannot work now: log in to it again in Settings, under Agents.",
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
        assert_eq!((view.note.as_str(), view.told.as_str()), ("", "Qwen4"));
        let view = MindView::of_session(&mind("glimmer", "medium"), &two());
        assert_eq!(view.told, "Glimmer · medium");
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
    fn a_task_is_made_ready_by_the_model_of_new_sessions_or_by_any_other() {
        let mut known = two();
        known.push(Known {
            id: "h/small".into(),
            label: "Small".into(),
            from: "Helper".into(),
            agent: true,
            ..Known::default()
        });
        let view = MindView::of_refine(&Mind::default(), &known);
        assert_eq!(told(&view.models), "[] glimmer qwen h/small");
        assert_eq!(view.models[3].label, "Small · Helper");
        assert!(view.efforts.is_empty() && view.agents.is_empty());
        let view = MindView::of_refine(&mind("qwen", "low"), &known);
        assert_eq!(told(&view.models), " glimmer [qwen] h/small");
        assert_eq!(told(&view.efforts), " off [low] high xhigh");
        let view = MindView::of_refine(&mind("gone", ""), &known);
        assert_eq!(told(&view.models), " glimmer qwen h/small [gone]");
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
    fn the_agent_is_picked_first_and_only_its_models_follow() {
        let mut known = two();
        assert!(
            MindView::of_session(&Mind::default(), &known)
                .agents
                .is_empty()
        );
        for (id, hidden) in [("h/big", true), ("h/small", false), ("h/tiny", false)] {
            known.push(Known {
                id: id.into(),
                label: id.into(),
                from: "Helper".into(),
                hidden,
                agent: true,
                away: true,
                ..Known::default()
            });
        }
        let view = MindView::of_session(&Mind::default(), &known);
        assert_eq!(
            told(&view.agents),
            "[] h/small",
            "it starts with one that is offered"
        );
        assert_eq!(view.agents[1].label, "Helper");
        assert_eq!(told(&view.models), "glimmer [qwen]");
        let view = MindView::of_agent(&mind("h/tiny", ""), &known);
        assert_eq!(view.told, "Helper · h/tiny");
        let on: Vec<bool> = view.agents.iter().map(|pick| pick.on).collect();
        assert_eq!(on, [false, true]);
        assert_eq!(told(&view.models), "h/small [h/tiny]");
        for one in &mut known[2..] {
            one.hidden = true;
        }
        assert!(
            MindView::of_session(&Mind::default(), &known)
                .agents
                .is_empty()
        );
        let view = MindView::of_session(&mind("h/big", ""), &known);
        assert_eq!(told(&view.agents), " [h/big]", "a session keeps its own");
        assert_eq!(told(&view.models), "[h/big]");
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
        let view = MindView::of_session(&mind("qwen", "low"), &known);
        assert_eq!(told(&view.efforts), " off [low] high xhigh");
        assert_eq!(
            MindView::of_agent(&Mind::default(), &[]),
            MindView::default()
        );
    }
}
