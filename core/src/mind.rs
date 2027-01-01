//! Which model answers, and how long it thinks before it does.

use serde::{Deserialize, Serialize};

use crate::conversation::Refused;

/// What the user chose. "" leaves it as it comes: the model already loaded, its usual effort.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mind {
    /// The id of a model.
    pub model: String,
    /// One of its efforts.
    pub effort: String,
}

/// How long a model can think.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Efforts {
    /// What it accepts, the shortest first. Empty when it has no such setting, or was never loaded.
    pub levels: Vec<String>,
    /// The one it uses when nothing is asked, "" when it cannot be told.
    pub usual: String,
}

/// A model there is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Known {
    /// What it is asked by.
    pub id: String,
    /// Its name.
    pub label: String,
    /// How long it can think.
    pub efforts: Efforts,
    /// It is loaded, as far as its server says.
    pub up: bool,
    /// The user does not want it offered. A session that has it keeps it.
    pub hidden: bool,
    /// What the user calls its server, "" when they gave it no name. The name of the agent, when one brings it.
    pub from: String,
    /// It comes with an agent that is a program of its own, and only that agent can use it.
    pub agent: bool,
    /// Its server is on the Internet: what is said to it leaves the user's network.
    pub away: bool,
    /// It cannot answer until the user logs in to what gives it.
    pub locked: bool,
}

impl Known {
    /// Who works with it: the name of an agent that is a program of its own, "" for Fennec.
    pub fn worker(&self) -> &str {
        if self.agent { &self.from } else { "" }
    }

    /// Its name, and the one of its server when that has one too. Its agent is told apart: it is picked first.
    pub fn title(&self) -> String {
        if self.from.is_empty() || self.agent {
            self.label.clone()
        } else {
            format!("{} · {}", self.label, self.from)
        }
    }
}

/// What the user changes in it. What is absent stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MindChange {
    /// Another model.
    pub model: Option<String>,
    /// Another effort.
    pub effort: Option<String>,
}

impl MindChange {
    /// It changes nothing.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl Mind {
    /// The model it stands for: the one chosen, else the one loaded, else the first. `None` when there is no model.
    /// One that is hidden, or on the Internet, only answers where it was chosen.
    pub fn of<'a>(&self, known: &'a [Known]) -> Option<&'a Known> {
        let chosen = known.iter().find(|model| model.id == self.model);
        let offered = || known.iter().filter(|model| !model.hidden && !model.away);
        chosen
            .or_else(|| offered().find(|model| model.up))
            .or_else(|| offered().next())
    }

    /// The effort to ask of a model, "" for its usual one. One it does not accept is never asked.
    pub fn effort_for(&self, efforts: &Efforts) -> &str {
        if efforts.levels.contains(&self.effort) {
            &self.effort
        } else {
            ""
        }
    }

    /// Changes it. An effort the next model does not accept is forgotten.
    pub fn change(&mut self, change: &MindChange, known: &[Known]) -> Result<(), Refused> {
        let mut next = self.clone();
        if let Some(model) = &change.model {
            if !model.is_empty() && !known.iter().any(|one| one.id == *model) {
                return Err(Refused("there is no such model"));
            }
            next.model.clone_from(model);
        }
        let efforts = next.of(known).map(|model| model.efforts.clone());
        let efforts = efforts.unwrap_or_default();
        if let Some(effort) = &change.effort {
            if !effort.is_empty() && !efforts.levels.contains(effort) {
                return Err(Refused("this model does not accept that effort"));
            }
            next.effort.clone_from(effort);
        }
        next.effort = next.effort_for(&efforts).to_owned();
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Two models: `glimmer`, and `qwen`, which is loaded.
    pub(crate) fn two() -> Vec<Known> {
        let efforts = |levels: &[&str], usual: &str| Efforts {
            levels: levels.iter().map(|&level| level.into()).collect(),
            usual: usual.into(),
        };
        vec![
            Known {
                id: "glimmer".into(),
                label: "Glimmer".into(),
                efforts: efforts(&["low", "medium", "high", "xhigh"], "xhigh"),
                ..Known::default()
            },
            Known {
                id: "qwen".into(),
                label: "Qwen4".into(),
                efforts: efforts(&["off", "low", "high", "xhigh"], "high"),
                up: true,
                ..Known::default()
            },
        ]
    }

    fn mind(model: &str, effort: &str) -> Mind {
        Mind {
            model: model.into(),
            effort: effort.into(),
        }
    }

    fn change(model: Option<&str>, effort: Option<&str>) -> MindChange {
        MindChange {
            model: model.map(Into::into),
            effort: effort.map(Into::into),
        }
    }

    #[test]
    fn without_a_choice_the_loaded_model_answers() {
        let known = two();
        let of = |model: &str| mind(model, "").of(&known).unwrap().id.as_str();
        assert_eq!(
            (of(""), of("glimmer"), of("gone")),
            ("qwen", "glimmer", "qwen")
        );
        assert_eq!(mind("glimmer", "").of(&[]), None);
        let mut idle = two();
        idle[1].up = false;
        assert_eq!(mind("", "").of(&idle), idle.first());
    }

    #[test]
    fn a_hidden_model_answers_only_where_it_was_chosen() {
        let mut known = two();
        known[1].hidden = true;
        let of = |model: &str| mind(model, "").of(&known).unwrap().id.as_str();
        assert_eq!((of(""), of("qwen")), ("glimmer", "qwen"));
        known[0].hidden = true;
        assert_eq!(mind("", "").of(&known), None);
    }

    #[test]
    fn nothing_leaves_for_the_internet_without_a_choice() {
        let mut known = two();
        known[1].away = true;
        let of = |known: &[Known], model: &str| {
            let model = mind(model, "").of(known).map(|model| model.id.clone());
            model.unwrap_or_default()
        };
        assert_eq!(of(&known, "qwen"), "qwen");
        assert_eq!(
            (of(&known, ""), of(&known, "gone")),
            ("glimmer".into(), "glimmer".into())
        );
        known.remove(0);
        assert_eq!(of(&known, ""), "", "not even when nothing else answers");
    }

    #[test]
    fn a_model_says_where_it_comes_from_when_that_has_a_name() {
        let mut one = two().remove(0);
        assert_eq!(one.title(), "Glimmer");
        one.from = "OpenRouter".into();
        assert_eq!(
            (one.title().as_str(), one.worker()),
            ("Glimmer · OpenRouter", "")
        );
        (one.from, one.agent) = ("Helper".into(), true);
        assert_eq!((one.title().as_str(), one.worker()), ("Glimmer", "Helper"));
    }

    #[test]
    fn an_effort_goes_with_a_model_that_accepts_it() {
        let known = two();
        let mut chosen = mind("", "");
        chosen.change(&change(None, Some("low")), &known).unwrap();
        chosen
            .change(&change(Some("glimmer"), None), &known)
            .unwrap();
        assert_eq!(chosen, mind("glimmer", "low"), "both accept it");
        chosen
            .change(&change(None, Some("medium")), &known)
            .unwrap();
        chosen.change(&change(Some("qwen"), None), &known).unwrap();
        assert_eq!(chosen, mind("qwen", ""), "only the first accepts it");
    }

    #[test]
    fn what_does_not_exist_is_refused() {
        let known = two();
        let mut chosen = mind("qwen", "low");
        for wrong in [
            change(Some("gpt"), None),
            change(None, Some("medium")),
            change(Some("glimmer"), Some("off")),
        ] {
            chosen.change(&wrong, &known).unwrap_err();
            assert_eq!(chosen, mind("qwen", "low"), "{wrong:?}");
        }
    }

    #[test]
    fn an_effort_chosen_for_another_model_is_never_asked() {
        let known = two();
        assert_eq!(mind("", "medium").effort_for(&known[1].efforts), "");
        assert_eq!(mind("", "off").effort_for(&known[1].efforts), "off");
    }
}
