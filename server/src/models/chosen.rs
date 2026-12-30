//! What the user set about the models, and what the environment decides in its place.

use std::collections::BTreeSet;

use fennec_core::view::models::Fixed;
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::error::{ApiError, Result};
use crate::models::provider::Provider;

/// What the user set. What is empty is left as it comes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chosen {
    /// The servers. Empty for the usual ones of this machine.
    pub servers: Vec<Provider>,
    /// The model that makes pictures.
    pub image_model: String,
    /// How many tokens a model holds, when its server does not say.
    pub context: Option<u64>,
    /// The models that are not offered, on the servers that offer all the others.
    pub hidden: BTreeSet<String>,
    /// A model picked in a session leaves what new sessions start with as it is.
    pub apart: bool,
}

/// What counts, once the environment had its say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Given {
    /// The servers to ask.
    pub servers: Vec<Provider>,
    /// The model that makes pictures, "" when its server says so.
    pub image_model: String,
    /// How many tokens a model holds, when its server does not say.
    pub context: Option<u64>,
}

impl Given {
    /// The environment first, then the user, then what is usual. The servers of the environment do not take the place of
    /// the user's: they come before.
    pub fn of(config: &Config, chosen: &Chosen) -> Self {
        let mine = &chosen.servers;
        let first = match (config.servers.is_empty(), mine.is_empty()) {
            (false, _) => config.servers.as_slice(),
            (true, true) => config.usual.as_slice(),
            (true, false) => &[],
        };
        let known = |url: &String| mine.iter().find(|one| one.url == *url).cloned();
        let mut servers: Vec<_> = first
            .iter()
            .map(|url| known(url).unwrap_or_else(|| Provider::at(url)))
            .collect();
        servers.extend(mine.iter().filter(|one| !first.contains(&one.url)).cloned());
        let image_model = [&config.image_model, &chosen.image_model];
        let image_model = image_model.into_iter().find(|name| !name.is_empty());
        Self {
            servers,
            image_model: image_model.cloned().unwrap_or_default(),
            context: config.context.or(chosen.context),
        }
    }
}

/// What the environment decides.
pub fn fixed(config: &Config) -> Fixed {
    Fixed {
        pictures: Fixed::by("FENNEC_IMAGE_MODEL", !config.image_model.is_empty()),
        context: Fixed::by("FENNEC_CONTEXT", config.context.is_some()),
    }
}

/// Why a server cannot be moved or removed, "" when it can.
pub fn held(config: &Config, url: &str) -> String {
    Fixed::by(
        "FENNEC_MODEL_URL",
        config.servers.iter().any(|one| one == url),
    )
}

impl Chosen {
    /// The servers the user can change. The usual ones become theirs, so that they stay when another one comes.
    pub fn mine(&mut self, config: &Config) -> &mut Vec<Provider> {
        if config.servers.is_empty() && self.servers.is_empty() {
            self.servers = config.usual.iter().map(|url| Provider::at(url)).collect();
        }
        &mut self.servers
    }

    /// The server of an address, to say something of it.
    pub fn server(&mut self, url: &str, config: &Config) -> Result<&mut Provider> {
        let given = config.servers.iter().any(|one| one == url);
        let mine = self.mine(config);
        let at = mine.iter().position(|one| one.url == url);
        let at = match at {
            Some(at) => at,
            None if given => {
                mine.push(Provider::at(url));
                mine.len() - 1
            }
            None => return Err(ApiError::missing(format!("There is no server at {url}"))),
        };
        Ok(&mut mine[at])
    }
}
