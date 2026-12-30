//! The settings of the models: where they are, which ones are offered, and what their servers do not say.

use serde::Serialize;

use crate::mind::Known;
use crate::text::plural;
use crate::view::mind::MindView;
use crate::view::pick::Pick;

/// The part of the settings screen about the models.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelsView {
    /// What new sessions start with.
    pub start: MindView,
    /// A model picked in a session leaves what new sessions start with as it is.
    pub apart: bool,
    /// The servers, in the order they are asked.
    pub servers: Vec<ServerLine>,
    /// The ones that can be talked to.
    pub models: Vec<ModelLine>,
    /// The one that makes pictures.
    pub pictures: Vec<Pick>,
    /// How many tokens a model holds, when its server does not say.
    pub context: Option<u64>,
    /// What the environment decides, so that it cannot be changed here.
    pub fixed: Fixed,
}

/// Why each setting cannot be changed here, "" when it can.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Fixed {
    /// The servers.
    pub servers: String,
    /// The model of the pictures.
    pub pictures: String,
    /// The number of tokens.
    pub context: String,
}

impl Fixed {
    /// The word for a setting the environment gives.
    pub fn by(variable: &str, given: bool) -> String {
        if given {
            format!(
                "Set by {variable} where Fennec is started. Take it out from there to change it here."
            )
        } else {
            String::new()
        }
    }
}

/// A server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServerLine {
    /// Its address.
    pub url: String,
    /// How it is, in words.
    pub standing: String,
    /// It answers.
    pub up: bool,
}

impl ServerLine {
    /// The line of a server that gives this many models, `None` when it does not answer.
    pub fn of(url: String, gives: Option<usize>) -> Self {
        Self {
            url,
            standing: gives
                .map_or_else(|| "Does not answer".into(), |count| plural(count, "model")),
            up: gives.is_some(),
        }
    }
}

/// A model that can be talked to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelLine {
    /// What it is asked by.
    pub id: String,
    /// Its name.
    pub label: String,
    /// How it is, in words.
    pub standing: &'static str,
    /// It is in the menus.
    pub offered: bool,
}

impl ModelLine {
    /// The line of a model.
    pub fn of(known: &Known) -> Self {
        Self {
            id: known.id.clone(),
            label: known.label.clone(),
            standing: if known.up { "Loaded" } else { "" },
            offered: !known.hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mind::tests::two;

    #[test]
    fn a_model_is_offered_unless_hidden() {
        let mut qwen = two().remove(1);
        let line = ModelLine::of(&qwen);
        assert_eq!((line.standing, line.offered), ("Loaded", true));
        qwen.hidden = true;
        assert!(!ModelLine::of(&qwen).offered);
    }

    #[test]
    fn a_server_says_how_many_models_it_gives_or_that_it_is_gone() {
        let line = |gives| ServerLine::of("http://a/v1".into(), gives).standing;
        assert_eq!(line(Some(1)), "1 model");
        assert_eq!(line(Some(3)), "3 models");
        assert_eq!(line(None), "Does not answer");
    }

    #[test]
    fn what_the_environment_decides_names_its_variable() {
        assert!(Fixed::by("FENNEC_CONTEXT", true).contains("FENNEC_CONTEXT"));
        assert_eq!(Fixed::by("FENNEC_CONTEXT", false), "");
    }
}
