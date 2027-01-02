//! The settings of the models: where they are, which ones are offered, and what their servers do not say.

use serde::Serialize;

use crate::mind::Known;
use crate::text::plural;
use crate::view::mcp::By;
use crate::view::mind::MindView;
use crate::view::pick::Pick;

/// Servers of the Internet that speak the API Fennec asks with, and where.
const PUBLIC: [(&str, &str); 5] = [
    ("OpenRouter", "https://openrouter.ai/api/v1"),
    ("OpenAI", "https://api.openai.com/v1"),
    ("Mistral", "https://api.mistral.ai/v1"),
    ("Groq", "https://api.groq.com/openai/v1"),
    ("DeepSeek", "https://api.deepseek.com/v1"),
];

/// The part of the settings screen about the models.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelsView {
    /// What new sessions start with.
    pub start: MindView,
    /// A model picked in a session leaves what new sessions start with as it is.
    pub apart: bool,
    /// What makes a task ready for an agent.
    pub refine: MindView,
    /// The servers, in the order they are asked, with their models.
    pub servers: Vec<ServerLine>,
    /// The agents that are programs of their own, with their models.
    pub agents: Vec<AgentLine>,
    /// Addresses to propose for one more.
    pub public: Vec<Pick>,
    /// The one that makes pictures.
    pub pictures: Vec<Pick>,
    /// How many tokens a model holds when its server does not say, as the user says.
    pub context: Option<u64>,
    /// What counts when the user does not say, in words.
    pub usual_context: String,
}

/// The well-known servers that are not among these addresses.
pub fn public(known: &[&str]) -> Vec<Pick> {
    let missing = PUBLIC.iter().filter(|(_, url)| !known.contains(url));
    missing
        .map(|(name, url)| Pick::new(*url, *name, false))
        .collect()
}

/// What the well-known server at this address is called.
pub fn name_of(url: &str) -> Option<&'static str> {
    let found = PUBLIC.iter().find(|(_, known)| *known == url);
    found.map(|(name, _)| *name)
}

/// Why something cannot be changed here, "" when it can: `variable` decides of it when it is `given`.
pub fn fixed(variable: &str, given: bool) -> String {
    if given {
        format!(
            "Set by {variable} where Fennec is started. Take it out from there to change it here."
        )
    } else {
        String::new()
    }
}

/// Which model makes pictures when the user picks none: the one of the environment, by its name when it is known.
pub fn usual_pictures(given: &str, name: Option<&str>) -> String {
    match given {
        "" => "The one its server names".into(),
        id => format!("{}, from FENNEC_IMAGE_MODEL", name.unwrap_or(id)),
    }
}

/// How many tokens a model holds when neither its server nor the user says.
pub fn usual_context(given: Option<u64>) -> String {
    given.map_or_else(
        || "Told by the server".into(),
        |tokens| format!("{tokens}, from FENNEC_CONTEXT"),
    )
}

/// Why a server gives no list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// It does not answer.
    Silent,
    /// It does not let Fennec in.
    Shut,
    /// It answers, without a list.
    NoList,
}

impl Trouble {
    /// In words. `by`: what it was given to open.
    fn words(self, by: By) -> &'static str {
        match self {
            Self::Silent => "Does not answer",
            Self::Shut => match by {
                By::Nothing => "It asks for a key",
                By::Headers => "It refuses the headers it is given",
                By::Key | By::Login => "It refuses the key it is given",
            },
            Self::NoList => "It gives no list: add its models by hand",
        }
    }
}

/// A server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServerLine {
    /// Its address, which is what it is known by.
    pub url: String,
    /// What the user calls it, "" for nothing.
    pub name: String,
    /// How it is, in words.
    pub standing: String,
    /// Something is wrong with it.
    pub trouble: bool,
    /// What opens it, which is never said.
    pub by: By,
    /// The names of the headers it is given.
    pub kept: Vec<String>,
    /// Why it cannot be moved or removed here, "" when it can.
    pub fixed: String,
    /// Its models that can be talked to.
    pub models: Vec<ModelLine>,
}

impl ServerLine {
    /// Says how it is, from its models and from why it gives no list.
    pub fn standing(mut self, trouble: Option<Trouble>) -> Self {
        let offered = self.models.iter().filter(|one| one.offered).count();
        self.standing = match trouble {
            Some(trouble) => trouble.words(self.by).into(),
            None if offered == self.models.len() => plural(offered, "model"),
            None => format!(
                "{}, {offered} in the menus",
                plural(self.models.len(), "model")
            ),
        };
        self.trouble = trouble.is_some();
        self
    }
}

/// Whether an agent that is a program of its own can work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// It is not installed.
    Missing,
    /// It waits for the user to log in.
    LoggedOut,
    /// It can.
    Ready,
}

/// An agent that is a program of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentLine {
    /// What it is known by.
    pub id: String,
    /// What the user calls it.
    pub name: String,
    /// How it is, in words.
    pub standing: String,
    /// What there is to do about its login: "in", "out", or "" for nothing.
    pub login: &'static str,
    /// Its models, once it can work.
    pub models: Vec<ModelLine>,
}

impl AgentLine {
    /// Says how it is.
    pub fn new(id: &str, name: &str, standing: Standing, models: Vec<ModelLine>) -> Self {
        let (words, login) = match standing {
            Standing::Missing => ("Not installed on this machine".into(), ""),
            Standing::LoggedOut => ("Installed, waits for you to log in".into(), "in"),
            Standing::Ready if models.is_empty() => {
                ("Logged in, but it tells no model".into(), "out")
            }
            Standing::Ready => (
                format!("Logged in, {}", plural(models.len(), "model")),
                "out",
            ),
        };
        Self {
            id: id.into(),
            name: name.into(),
            standing: words,
            login,
            // What it had before stays known to Fennec, but there is nothing to set about it.
            models: if standing == Standing::Ready {
                models
            } else {
                Vec::new()
            },
        }
    }
}

/// A model that can be talked to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ModelLine {
    /// What it is asked by.
    pub id: String,
    /// Its name.
    pub label: String,
    /// How it is, in words.
    pub standing: String,
    /// It is in the menus.
    pub offered: bool,
    /// The user added it: its server does not tell of it.
    pub added: bool,
    /// The name the user gave it, "" for the one of its server.
    pub named: String,
    /// How many tokens it holds, as the user says.
    pub tokens: Option<u64>,
    /// The same, as far as it is known.
    pub holds: Option<u64>,
}

impl ModelLine {
    /// The line of a model. `giver`: the server that gives this name in the place of its own, "" when it is its own.
    pub fn of(known: &Known, giver: &str) -> Self {
        Self {
            id: known.id.clone(),
            label: known.label.clone(),
            standing: match giver {
                "" if known.away || !known.up => String::new(),
                "" => "Loaded".into(),
                giver => format!("Given by {giver}, which is before"),
            },
            offered: !known.hidden,
            ..Self::default()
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
        let line = ModelLine::of(&qwen, "");
        assert_eq!((line.standing.as_str(), line.offered), ("Loaded", true));
        qwen.hidden = true;
        assert!(!ModelLine::of(&qwen, "").offered);
    }

    #[test]
    fn a_model_says_why_it_is_not_the_one_that_answers() {
        let mut qwen = two().remove(1);
        let said = |known: &Known, giver: &str| ModelLine::of(known, giver).standing;
        assert_eq!(said(&qwen, "Box"), "Given by Box, which is before");
        qwen.away = true;
        assert_eq!(said(&qwen, ""), "", "nothing is loaded for the user there");
    }

    #[test]
    fn a_server_says_how_many_models_it_gives_or_what_is_wrong() {
        let line = |offered: &[bool], by, trouble| {
            let models = offered.iter().map(|offered| ModelLine {
                offered: *offered,
                ..ModelLine::default()
            });
            let line = ServerLine {
                url: String::new(),
                name: String::new(),
                standing: String::new(),
                trouble: false,
                by,
                kept: Vec::new(),
                fixed: String::new(),
                models: models.collect(),
            };
            line.standing(trouble).standing
        };
        assert_eq!(line(&[true], By::Nothing, None), "1 model");
        assert_eq!(line(&[true; 3], By::Nothing, None), "3 models");
        assert_eq!(
            line(&[true, false, false], By::Key, None),
            "3 models, 1 in the menus"
        );
        assert_eq!(
            line(&[], By::Nothing, Some(Trouble::Silent)),
            "Does not answer"
        );
        assert_eq!(
            line(&[], By::Nothing, Some(Trouble::Shut)),
            "It asks for a key"
        );
        assert!(line(&[], By::Key, Some(Trouble::Shut)).contains("refuses the key"));
        assert!(line(&[], By::Headers, Some(Trouble::Shut)).contains("refuses the headers"));
        assert!(line(&[true], By::Key, Some(Trouble::NoList)).contains("by hand"));
    }

    #[test]
    fn an_agent_says_what_it_waits_for() {
        let line = |standing, models| AgentLine::new("a", "A", standing, models);
        let one = || vec![ModelLine::default()];
        let said = |line: AgentLine| (line.standing, line.login, line.models.len());
        let logged = "Logged in, 1 model".to_owned();
        assert_eq!(said(line(Standing::Ready, one())), (logged, "out", 1));
        assert_eq!(line(Standing::Ready, Vec::new()).login, "out");
        let waits = line(Standing::LoggedOut, one());
        assert_eq!((waits.login, waits.models.len()), ("in", 0));
        assert_eq!(line(Standing::Missing, one()).login, "");
    }

    #[test]
    fn a_server_that_is_there_is_no_longer_proposed() {
        assert_eq!(public(&[]).len(), PUBLIC.len());
        let left = public(&["http://box/v1", "https://openrouter.ai/api/v1"]);
        assert_eq!(left.len(), PUBLIC.len() - 1);
        assert_eq!(left[0].label, "OpenAI");
        assert_eq!(name_of("https://api.openai.com/v1"), Some("OpenAI"));
        assert_eq!(name_of("http://box/v1"), None);
    }

    #[test]
    fn what_the_environment_decides_names_its_variable() {
        assert!(fixed("FENNEC_MODEL_URL", true).contains("FENNEC_MODEL_URL"));
        assert_eq!(fixed("FENNEC_MODEL_URL", false), "");
    }

    #[test]
    fn what_counts_without_a_choice_names_where_it_comes_from() {
        assert_eq!(usual_pictures("", None), "The one its server names");
        assert_eq!(
            usual_pictures("flux", Some("FLUX")),
            "FLUX, from FENNEC_IMAGE_MODEL"
        );
        assert_eq!(
            usual_pictures("flux", None),
            "flux, from FENNEC_IMAGE_MODEL"
        );
        assert_eq!(usual_context(None), "Told by the server");
        assert_eq!(usual_context(Some(9000)), "9000, from FENNEC_CONTEXT");
    }
}
