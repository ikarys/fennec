//! A model server as the user set it: where it is, what opens it, and what they say of its models.

use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;

use axum::http::Uri;
use fennec_core::mind::Known;
use fennec_engine::tools::web::public::is_public;
use serde::{Deserialize, Serialize};

use crate::engine::model::Model;
use crate::error::{ApiError, Result};
use crate::http_json::Caller;
use crate::models::api_key::ApiKey;
use crate::models::listed::Served;

/// Ends of the names that stay in the user's network.
const HOME: [&str; 6] = ["localhost", "local", "lan", "home", "internal", "arpa"];

/// A server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Written")]
pub struct Provider {
    /// The address of its API. Unique.
    pub url: String,
    /// What the user calls it, "" for nothing.
    pub name: String,
    /// What opens it.
    pub key: ApiKey,
    /// The models that are offered. `None` for all of them, but the ones that were taken out.
    pub shown: Option<BTreeSet<String>>,
    /// What the user says of its models, by id.
    pub models: BTreeMap<String, Own>,
}

/// What the user says of a model.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    /// Its name, "" for the one its server gives.
    pub label: String,
    /// How many tokens it holds. `None` to count on its server.
    pub tokens: Option<u64>,
    /// Its server may not tell of it: it is there all the same.
    pub added: bool,
}

/// How a server can be written in the settings: an address was enough for a long time.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    /// Its address alone.
    Url(String),
    /// All of it.
    Whole {
        url: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        key: ApiKey,
        #[serde(default)]
        shown: Option<BTreeSet<String>>,
        #[serde(default)]
        models: BTreeMap<String, Own>,
    },
}

impl From<Written> for Provider {
    fn from(written: Written) -> Self {
        match written {
            Written::Url(url) => Self::at(&url),
            Written::Whole {
                url,
                name,
                key,
                shown,
                models,
            } => Self {
                url,
                name,
                key,
                shown,
                models,
            },
        }
    }
}

impl Provider {
    /// The server of an address, with nothing said of it.
    pub fn at(url: &str) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }

    /// Whether it is on the Internet: what is said to it then leaves the user's network.
    pub fn is_away(&self) -> bool {
        is_away(&self.url)
    }

    /// Its name, else its address.
    pub fn title(&self) -> &str {
        if self.name.is_empty() {
            &self.url
        } else {
            &self.name
        }
    }

    /// How it is spoken to.
    pub fn caller(&self) -> Caller<'_> {
        Caller {
            key: self.key.text(),
            away: self.is_away(),
        }
    }

    /// Its models: the ones it lists, as the user calls them, then the ones the user added. `up`: it answers.
    pub fn models(
        &self,
        mut listed: Vec<Served>,
        up: bool,
        hidden: &BTreeSet<String>,
    ) -> Vec<Served> {
        for (id, _) in self.models.iter().filter(|(_, own)| own.added) {
            if !listed.iter().any(|one| one.known.id == *id) {
                listed.push(self.added(id, up));
            }
        }
        let away = self.is_away();
        for Served { known, model, .. } in &mut listed {
            known.hidden = match &self.shown {
                Some(shown) => !shown.contains(&known.id),
                None => hidden.contains(&known.id),
            };
            known.from.clone_from(&self.name);
            (known.away, model.away) = (away, away);
            model.key = self.key.clone();
            if let Some(own) = self.models.get(&known.id) {
                if !own.label.is_empty() {
                    known.label.clone_from(&own.label);
                }
                model.holds = own.tokens.or(model.holds);
            }
        }
        listed
    }

    /// A model its server does not tell of.
    fn added(&self, id: &str, up: bool) -> Served {
        Served {
            known: Known {
                id: id.into(),
                label: id.into(),
                up,
                ..Known::default()
            },
            model: Model {
                url: self.url.clone(),
                id: id.into(),
                ..Model::default()
            },
            talks: true,
            draws: false,
        }
    }
}

/// The address of an API, from what was typed: `192.168.1.20:8080` is enough.
pub fn address(typed: &str) -> Result<String> {
    let typed = typed.trim();
    let whole = if typed.contains("://") {
        typed.to_owned()
    } else {
        let near = format!("http://{typed}");
        if is_away(&near) {
            format!("https://{typed}")
        } else {
            near
        }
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

/// The name of the machine in an address.
pub fn host(url: &str) -> String {
    let uri: Option<Uri> = url.parse().ok();
    let host = uri.as_ref().and_then(Uri::host).unwrap_or_default();
    host.trim_matches(['[', ']']).trim_end_matches('.').into()
}

/// Whether an address is on the Internet, as far as it says itself. A name of a home that looks like any other counts as
/// one: its models are only waited to be picked, instead of being taken by themselves.
fn is_away(url: &str) -> bool {
    let host = host(url);
    match host.parse::<IpAddr>() {
        Ok(ip) => is_public(ip),
        Err(_) => host
            .rsplit_once('.')
            .is_some_and(|(_, end)| !HOME.contains(&end)),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::models::listed;

    #[test]
    fn an_address_is_completed_or_refused() {
        let whole = |typed: &str| address(typed).unwrap();
        assert_eq!(whole(" 192.168.1.20:8080 "), "http://192.168.1.20:8080/v1");
        assert_eq!(whole("https://box/v1/"), "https://box/v1");
        assert_eq!(whole("http://box/api/v3"), "http://box/api/v3");
        assert_eq!(
            whole("openrouter.ai/api/v1"),
            "https://openrouter.ai/api/v1"
        );
        for bad in ["", "ftp://box", "a b", "http://", "http://box/v1?key=1"] {
            assert!(address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn what_is_on_the_internet_is_told_from_the_rest() {
        for away in [
            "https://openrouter.ai/api/v1",
            "http://1.1.1.1/v1",
            "https://api.openai.com.",
        ] {
            assert!(is_away(away), "{away}");
        }
        for near in [
            "http://127.0.0.1:8080/v1",
            "http://[::1]:80/v1",
            "http://192.168.1.20/v1",
            "http://box/v1",
            "http://box.lan:1/v1",
            "http://localhost:1/v1",
        ] {
            assert!(!is_away(near), "{near}");
        }
    }

    #[test]
    fn an_address_alone_is_read_as_a_server() {
        let read: Vec<Provider> =
            serde_json::from_value(json!(["http://a/v1", { "url": "http://b/v1", "name": "B" }]))
                .unwrap();
        assert_eq!(read[0], Provider::at("http://a/v1"));
        assert_eq!(read[1].name, "B");
        let again: Vec<Provider> = serde_json::from_value(json!(read)).unwrap();
        assert_eq!(read, again);
    }

    #[test]
    fn what_the_user_says_of_a_model_wins_and_what_they_add_is_there() {
        let own = |label: &str, tokens, added| Own {
            label: label.into(),
            tokens,
            added,
        };
        let box_ = Provider {
            name: "Box".into(),
            shown: Some(["mine".into()].into()),
            models: [
                ("one".into(), own("First", Some(9), false)),
                ("mine".into(), own("", None, true)),
                ("gone".into(), own("Old", None, false)),
            ]
            .into(),
            ..Provider::at("https://box.example/v1")
        };
        let line = |id: &str| {
            listed::read(&box_.url, &json!({ "id": id, "context_length": 9000 })).unwrap()
        };
        let models = box_.models(vec![line("one"), line("two")], true, &BTreeSet::new());
        let told: Vec<_> = models
            .iter()
            .map(|one| (one.known.title(), one.model.holds, one.known.hidden))
            .collect();
        assert_eq!(
            told,
            [
                ("First · Box".into(), Some(9), true),
                ("two · Box".into(), Some(9000), true),
                ("mine · Box".into(), None, false),
            ]
        );
        assert!(models.iter().all(|one| one.known.away && one.model.away));
    }
}
