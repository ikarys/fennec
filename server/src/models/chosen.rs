//! What the user set about the models, and what the environment decides in its place.

use std::collections::BTreeSet;

use axum::http::Uri;
use fennec_core::view::models::Fixed;
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::error::{ApiError, Result};

/// The most tokens that can be told of a model: beyond, it is a slip of the hand.
const MOST: u64 = 10_000_000;

/// What the user set. What is empty is left as it comes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chosen {
    /// The addresses of the servers. Empty for the usual ones of this machine.
    pub servers: Vec<String>,
    /// The model that makes pictures.
    pub image_model: String,
    /// How many tokens a model holds, when its server does not say.
    pub context: Option<u64>,
    /// The models that are not offered.
    pub hidden: BTreeSet<String>,
    /// A model picked in a session leaves what new sessions start with as it is.
    pub apart: bool,
}

/// One change.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Edit {
    /// Asks one more server.
    Add {
        /// Its address.
        url: String,
    },
    /// Asks a server no more. Without any left, the usual ones are back.
    Remove {
        /// Its address.
        url: String,
    },
    /// Offers a model, or not.
    Offer {
        /// Its id.
        id: String,
        /// It is in the menus.
        on: bool,
    },
    /// Says which model makes pictures.
    Pictures {
        /// Its id, "" to let the servers say.
        id: String,
    },
    /// Says how many tokens a model holds.
    Context {
        /// `None` to count on the servers.
        tokens: Option<u64>,
    },
    /// Keeps what new sessions start with apart from what is picked in a session.
    Apart {
        /// It is.
        apart: bool,
    },
}

/// What counts, once the environment had its say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Given {
    /// The addresses to ask.
    pub servers: Vec<String>,
    /// The model that makes pictures, "" when its server says so.
    pub image_model: String,
    /// How many tokens a model holds, when its server does not say.
    pub context: Option<u64>,
}

impl Given {
    /// The environment first, then the user, then what is usual.
    pub fn of(config: &Config, chosen: &Chosen) -> Self {
        let servers = [&config.servers, &chosen.servers, &config.usual];
        let servers = servers.into_iter().find(|some| !some.is_empty());
        let image_model = [&config.image_model, &chosen.image_model];
        let image_model = image_model.into_iter().find(|name| !name.is_empty());
        Self {
            servers: servers.cloned().unwrap_or_default(),
            image_model: image_model.cloned().unwrap_or_default(),
            context: config.context.or(chosen.context),
        }
    }
}

/// What the environment decides.
pub fn fixed(config: &Config) -> Fixed {
    Fixed {
        servers: Fixed::by("FENNEC_MODEL_URL", !config.servers.is_empty()),
        pictures: Fixed::by("FENNEC_IMAGE_MODEL", !config.image_model.is_empty()),
        context: Fixed::by("FENNEC_CONTEXT", config.context.is_some()),
    }
}

impl Chosen {
    /// Makes a change, unless the environment decides of it.
    pub fn edit(&mut self, edit: Edit, config: &Config) -> Result<()> {
        let fixed = fixed(config);
        let why = match &edit {
            Edit::Add { .. } | Edit::Remove { .. } => fixed.servers,
            Edit::Pictures { .. } => fixed.pictures,
            Edit::Context { .. } => fixed.context,
            Edit::Offer { .. } | Edit::Apart { .. } => String::new(),
        };
        if !why.is_empty() {
            return Err(ApiError::busy(why));
        }
        match edit {
            Edit::Add { url } => {
                let url = address(&url)?;
                let mut servers = Given::of(config, self).servers;
                if servers.contains(&url) {
                    return Err(ApiError::busy(format!("{url} is in the list already")));
                }
                servers.push(url);
                self.servers = servers;
            }
            Edit::Remove { url } => {
                self.servers = Given::of(config, self).servers;
                self.servers.retain(|one| *one != url);
            }
            Edit::Offer { id, on: true } => {
                self.hidden.remove(&id);
            }
            Edit::Offer { id, on: false } => {
                self.hidden.insert(id);
            }
            Edit::Pictures { id } => self.image_model = id,
            Edit::Context { tokens } => {
                if tokens.is_some_and(|tokens| tokens == 0 || tokens > MOST) {
                    return Err(ApiError::invalid("Give a number of tokens, like 32768"));
                }
                self.context = tokens;
            }
            Edit::Apart { apart } => self.apart = apart,
        }
        Ok(())
    }
}

/// The address of an API, from what was typed: `192.168.1.20:8080` is enough.
fn address(typed: &str) -> Result<String> {
    let typed = typed.trim();
    let whole = if typed.contains("://") {
        typed.to_owned()
    } else {
        format!("http://{typed}")
    };
    let read: Option<Uri> = whole.parse().ok();
    let read = read.filter(|uri| {
        matches!(uri.scheme_str(), Some("http" | "https"))
            && uri.host().is_some_and(|host| !host.is_empty())
            && uri.query().is_none()
    });
    let Some(uri) = read else {
        let message = "Give the address of a server, like http://192.168.1.20:8080/v1";
        return Err(ApiError::invalid(message));
    };
    // Every server that speaks this API has it there.
    let path = if uri.path() == "/" { "/v1" } else { "" };
    Ok(format!("{}{path}", whole.trim_end_matches('/')))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn config() -> Config {
        Config {
            data: PathBuf::new(),
            port: 0,
            home: PathBuf::new(),
            servers: Vec::new(),
            usual: vec!["http://usual/v1".into()],
            image_model: String::new(),
            context: None,
        }
    }

    #[test]
    fn an_address_is_completed_or_refused() {
        let whole = |typed: &str| address(typed).unwrap();
        assert_eq!(whole(" 192.168.1.20:8080 "), "http://192.168.1.20:8080/v1");
        assert_eq!(whole("https://box/v1/"), "https://box/v1");
        assert_eq!(whole("http://box/api/v3"), "http://box/api/v3");
        for bad in ["", "ftp://box", "a b", "http://", "http://box/v1?key=1"] {
            assert!(address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_usual_servers_stay_when_one_is_added_and_come_back_when_none_is_left() {
        let (config, mut chosen) = (config(), Chosen::default());
        let servers = |chosen: &Chosen| Given::of(&config, chosen).servers;
        let add = |url: &str| Edit::Add { url: url.into() };
        let remove = |url: &str| Edit::Remove { url: url.into() };
        chosen.edit(add("box:1"), &config).unwrap();
        assert_eq!(servers(&chosen), ["http://usual/v1", "http://box:1/v1"]);
        assert!(chosen.edit(add("box:1/v1"), &config).is_err(), "twice");
        chosen.edit(remove("http://usual/v1"), &config).unwrap();
        assert_eq!(servers(&chosen), ["http://box:1/v1"]);
        chosen.edit(remove("http://box:1/v1"), &config).unwrap();
        assert_eq!(servers(&chosen), ["http://usual/v1"]);
    }

    #[test]
    fn what_the_environment_decides_is_not_changed_here() {
        let config = Config {
            servers: vec!["http://env/v1".into()],
            context: Some(9),
            ..config()
        };
        let mut chosen = Chosen {
            servers: vec!["http://mine/v1".into()],
            image_model: "flux".into(),
            context: Some(3),
            ..Chosen::default()
        };
        let given = Given::of(&config, &chosen);
        assert_eq!(
            (given.servers, given.context),
            (config.servers.clone(), Some(9))
        );
        assert_eq!(
            given.image_model, "flux",
            "the environment says nothing of it"
        );
        let refused = chosen.edit(Edit::Context { tokens: Some(5) }, &config);
        assert!(refused.unwrap_err().message.contains("FENNEC_CONTEXT"));
        let edit = Edit::Pictures { id: "krea".into() };
        chosen.edit(edit, &config).unwrap();
        assert_eq!(chosen.image_model, "krea");
    }

    #[test]
    fn a_model_cannot_hold_nothing() {
        let (config, mut chosen) = (config(), Chosen::default());
        let mut hold = |tokens| chosen.edit(Edit::Context { tokens }, &config).is_ok();
        assert!(hold(Some(32_768)) && hold(None));
        assert!(!hold(Some(0)) && !hold(Some(MOST + 1)));
    }
}
