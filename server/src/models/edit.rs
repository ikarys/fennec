//! What the user changes about the models.

use fennec_core::mind::MindChange;
use fennec_core::view::models::name_of;
use serde::Deserialize;

use crate::config::Config;
use crate::error::{ApiError, Result};
use crate::models::api_key::ApiKey;
use crate::models::chosen::{self, Chosen, Given};
use crate::models::provider::{self, Own, Provider};
use crate::typed_headers::Header;

/// The most tokens that can be told of a model: beyond, it is a slip of the hand.
const MOST: u64 = 10_000_000;

/// One change.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Edit {
    /// Asks one more server.
    Add {
        /// What to call it, "" for nothing.
        name: String,
        /// Its address.
        at: String,
        /// What opens it.
        way: Way,
    },
    /// Sets a server again. A key that was kept and is left empty stays.
    Change {
        /// The address it had.
        url: String,
        /// What to call it from now on.
        name: String,
        /// The address it has now.
        at: String,
        /// What opens it.
        way: Way,
    },
    /// Asks a server no more. Without any left, the usual ones are back.
    Remove {
        /// Its address.
        url: String,
    },
    /// Asks a server again for its list.
    Look {
        /// Its address.
        url: String,
    },
    /// Adds a model its server does not tell of.
    AddModel {
        /// The address of its server.
        url: String,
        /// Its id there.
        id: String,
        /// Its name, "" for its id.
        label: String,
        /// How many tokens it holds.
        tokens: Option<u64>,
    },
    /// Says something of a model, in the place of its server.
    SetModel {
        /// The address of its server.
        url: String,
        /// Its id there.
        id: String,
        /// Its name, "" for the one of its server.
        label: String,
        /// How many tokens it holds. `None` to count on its server.
        tokens: Option<u64>,
    },
    /// Forgets a model that was added.
    DropModel {
        /// The address of its server.
        url: String,
        /// Its id there.
        id: String,
    },
    /// Offers a model, or not.
    Offer {
        /// The address of its server, or the id of its agent.
        url: String,
        /// Its id.
        id: String,
        /// It is in the menus.
        on: bool,
    },
    /// Says which model makes pictures.
    Pictures {
        /// Its id, "" to let the environment say, else the servers.
        id: String,
    },
    /// Says how many tokens a model holds.
    Context {
        /// `None` to count on the environment, else on the servers.
        tokens: Option<u64>,
    },
    /// Keeps what new sessions start with apart from what is picked in a session.
    Apart {
        /// It is.
        apart: bool,
    },
    /// Says what makes a task ready for an agent.
    Refine(MindChange),
}

/// What opens a server.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum Way {
    /// Nothing is asked for.
    Nothing,
    /// An API key.
    Key {
        /// The key, "" for the one that is kept.
        key: String,
    },
    /// The key in headers of its own, in the place of the usual one.
    Headers {
        /// All of them. One that is kept and is left empty stays.
        headers: Vec<Header>,
    },
}

impl Edit {
    /// Makes the change, unless the environment decides of it.
    pub fn make(self, chosen: &mut Chosen, config: &Config) -> Result<()> {
        match self {
            Self::Add { name, at, way } => {
                let mut server = set(&name, &at, way, None)?;
                alone(&server.url, None, chosen, config)?;
                // What is told to it leaves, or is paid: the user says which models they want. They can be hundreds.
                let some = server.is_away() || !server.key.is_empty();
                server.shown = some.then(Default::default);
                chosen.mine(config).push(server);
            }
            Self::Change { url, name, at, way } => {
                let old = chosen.server(&url, config)?.clone();
                let next = set(&name, &at, way, Some(&old))?;
                if next.url != url {
                    allowed(chosen::held(config, &url))?;
                    alone(&next.url, Some(&url), chosen, config)?;
                }
                *chosen.server(&url, config)? = next;
            }
            Self::Remove { url } => {
                allowed(chosen::held(config, &url))?;
                chosen.mine(config).retain(|one| one.url != url);
            }
            // The shelf does both: a list that is read again, and a choice among the models there are.
            Self::Look { .. } | Self::Refine(_) => {}
            Self::AddModel {
                url,
                id,
                label,
                tokens,
            } => {
                let id = id.trim();
                if id.is_empty() {
                    return Err(ApiError::invalid("Give the name its server knows it by"));
                }
                let server = chosen.server(&url, config)?;
                if server.models.get(id).is_some_and(|own| own.added) {
                    return Err(ApiError::busy(format!("{id} is in the list already")));
                }
                server.models.insert(id.into(), own(&label, tokens, true)?);
                offer(chosen, &url, id, true, config)?;
            }
            Self::SetModel {
                url,
                id,
                label,
                tokens,
            } => {
                let models = &mut chosen.server(&url, config)?.models;
                let added = models.get(&id).is_some_and(|own| own.added);
                let next = own(&label, tokens, added)?;
                if next == Own::default() {
                    models.remove(&id);
                } else {
                    models.insert(id, next);
                }
            }
            Self::DropModel { url, id } => {
                let server = chosen.server(&url, config)?;
                server.models.remove(&id);
                server.shown.iter_mut().for_each(|shown| {
                    shown.remove(&id);
                });
            }
            Self::Offer { url, id, on } => offer(chosen, &url, &id, on, config)?,
            Self::Pictures { id } => chosen.image_model = id,
            Self::Context { tokens } => chosen.context = counted(tokens)?,
            Self::Apart { apart } => chosen.apart = apart,
        }
        Ok(())
    }
}

/// Refuses what the environment decides. `why` is "" when it does not.
fn allowed(why: String) -> Result<()> {
    if why.is_empty() {
        Ok(())
    } else {
        Err(ApiError::busy(why))
    }
}

/// Refuses a second server at the same address. `but` is the one that moves.
fn alone(url: &str, but: Option<&str>, chosen: &Chosen, config: &Config) -> Result<()> {
    let servers = Given::of(config, chosen).servers;
    let mut others = servers.iter().filter(|one| Some(one.url.as_str()) != but);
    if others.any(|one| one.url == url) {
        return Err(ApiError::busy(format!("{url} is in the list already")));
    }
    Ok(())
}

/// A server, from what was typed. What was not typed again is taken from what it was.
fn set(name: &str, at: &str, way: Way, old: Option<&Provider>) -> Result<Provider> {
    let mut server = Provider {
        url: provider::address(at)?,
        ..old.cloned().unwrap_or_default()
    };
    server.key = match way {
        Way::Nothing => ApiKey::default(),
        Way::Key { key } => match (ApiKey::typed(&key), server.key) {
            (typed, _) if !typed.is_empty() => typed,
            (_, kept @ ApiKey::Bearer(_)) if !kept.is_empty() => kept,
            _ => return Err(ApiError::invalid("Give the API key")),
        },
        Way::Headers { headers } => server.key.in_headers(headers)?,
    };
    if !server.key.is_empty() && server.is_away() && server.url.starts_with("http://") {
        let message = "Anyone on the way could read this key: give an address in https://";
        return Err(ApiError::invalid(message));
    }
    server.name = match name.trim() {
        // The menus say where a model that is not at home comes from.
        "" if server.is_away() => {
            name_of(&server.url).map_or_else(|| provider::host(&server.url), Into::into)
        }
        name => name.into(),
    };
    Ok(server)
}

/// What is said of a model.
fn own(label: &str, tokens: Option<u64>, added: bool) -> Result<Own> {
    Ok(Own {
        label: label.trim().into(),
        tokens: counted(tokens)?,
        added,
    })
}

/// Offers a model, or not.
fn offer(chosen: &mut Chosen, url: &str, id: &str, on: bool, config: &Config) -> Result<()> {
    let listed = if url.is_empty() {
        // The model of an agent, which has no address.
        &mut None
    } else {
        &mut chosen.server(url, config)?.shown
    };
    let (names, there) = match listed {
        Some(shown) => (shown, on),
        None => (&mut chosen.hidden, !on),
    };
    if there {
        names.insert(id.into());
    } else {
        names.remove(id);
    }
    Ok(())
}

/// A number of tokens that makes sense.
fn counted(tokens: Option<u64>) -> Result<Option<u64>> {
    if tokens.is_some_and(|tokens| tokens == 0 || tokens > MOST) {
        return Err(ApiError::invalid("Give a number of tokens, like 32768"));
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::{Value, json};

    use super::*;

    const USUAL: &str = "http://usual/v1";
    const ROUTER: &str = "https://router.example/v1";

    fn config() -> Config {
        Config {
            data: PathBuf::new(),
            port: 0,
            home: PathBuf::new(),
            disks: |_| Vec::new(),
            servers: Vec::new(),
            usual: vec![USUAL.into()],
            image_model: String::new(),
            context: None,
            path: Vec::new(),
        }
    }

    /// Makes a change as the page sends it.
    fn make(chosen: &mut Chosen, config: &Config, edit: Value) -> Result<()> {
        let edit: Edit = serde_json::from_value(edit).unwrap();
        let mut next = chosen.clone();
        edit.make(&mut next, config)?;
        *chosen = next;
        Ok(())
    }

    /// The change that adds a server.
    fn add(at: &str, way: &Value) -> Value {
        json!({ "do": "add", "name": "", "at": at, "way": way })
    }

    /// The addresses that are asked.
    fn asked(chosen: &Chosen, config: &Config) -> Vec<String> {
        let servers = Given::of(config, chosen).servers;
        servers.into_iter().map(|one| one.url).collect()
    }

    fn nothing() -> Value {
        json!({ "by": "nothing" })
    }

    fn key(key: &str) -> Value {
        json!({ "by": "key", "key": key })
    }

    /// Settings with one server that has a key.
    fn with_router() -> Chosen {
        let mut chosen = Chosen::default();
        make(&mut chosen, &config(), add("router.example", &key("hush"))).unwrap();
        chosen
    }

    #[test]
    fn the_usual_servers_stay_when_one_is_added_and_come_back_when_none_is_left() {
        let (config, mut chosen) = (config(), Chosen::default());
        let remove = |url: &str| json!({ "do": "remove", "url": url });
        make(&mut chosen, &config, add("box:1", &nothing())).unwrap();
        assert_eq!(asked(&chosen, &config), [USUAL, "http://box:1/v1"]);
        assert!(make(&mut chosen, &config, add("box:1/v1", &nothing())).is_err());
        make(&mut chosen, &config, remove(USUAL)).unwrap();
        assert_eq!(asked(&chosen, &config), ["http://box:1/v1"]);
        make(&mut chosen, &config, remove("http://box:1/v1")).unwrap();
        assert_eq!(asked(&chosen, &config), [USUAL]);
    }

    #[test]
    fn a_server_with_a_key_offers_nothing_until_it_is_ticked() {
        let chosen = with_router();
        let router = &chosen.servers[1];
        assert_eq!(
            (router.url.as_str(), router.name.as_str()),
            (ROUTER, "router.example")
        );
        assert_eq!(router.shown, Some([].into()));
        let mut chosen = chosen.clone();
        let offer = |on| json!({ "do": "offer", "url": ROUTER, "id": "one", "on": on });
        make(&mut chosen, &config(), offer(true)).unwrap();
        assert_eq!(chosen.servers[1].shown, Some(["one".into()].into()));
        make(&mut chosen, &config(), offer(false)).unwrap();
        assert_eq!(
            chosen,
            with_router(),
            "the other servers have nothing to do with it"
        );
    }

    #[test]
    fn a_key_stays_until_another_one_is_typed_or_it_is_taken_out() {
        let mut chosen = with_router();
        let mut change = |at: &str, way: &Value| {
            let edit = json!({ "do": "change", "url": chosen.servers[1].url, "name": "R", "at": at, "way": way });
            make(&mut chosen, &config(), edit).map(|()| {
                let one = &chosen.servers[1];
                (one.url.clone(), one.key.clone())
            })
        };
        let left = |url: &str, key: &str| Ok((url.to_owned(), ApiKey::typed(key)));
        assert_eq!(change(ROUTER, &key("")), left(ROUTER, "hush"));
        assert_eq!(
            change("router.example/v2", &key("new")),
            left("https://router.example/v2", "new")
        );
        assert!(
            change("http://router.example/v2", &key(""))
                .unwrap_err()
                .message
                .contains("https")
        );
        let headers =
            json!({ "by": "headers", "headers": [{ "name": "X-Key", "value": "other" }] });
        assert_eq!(change(ROUTER, &headers).unwrap().1.sent()["x-key"], "other");
        assert!(change("http://router.example/v1", &headers).is_err());
        assert!(
            change(ROUTER, &key("")).is_err(),
            "a header is not the usual key"
        );
        assert_eq!(change(ROUTER, &nothing()), left(ROUTER, ""));
        assert!(change(ROUTER, &key(" ")).is_err(), "there is none left");
        assert!(change(USUAL, &nothing()).is_err(), "there is one there");
    }

    #[test]
    fn a_model_is_added_named_and_dropped() {
        let (config, mut chosen) = (config(), with_router());
        let model = |what: &str, id: &str, label: &str, tokens: Option<u64>| json!({ "do": what, "url": ROUTER, "id": id, "label": label, "tokens": tokens });
        make(
            &mut chosen,
            &config,
            model("add_model", " mine ", "", Some(9)),
        )
        .unwrap();
        for refused in [
            model("add_model", "mine", "", None),
            model("add_model", " ", "", None),
            model("set_model", "mine", "", Some(0)),
        ] {
            make(&mut chosen, &config, refused).unwrap_err();
        }
        make(
            &mut chosen,
            &config,
            model("set_model", "mine", "Mine", None),
        )
        .unwrap();
        make(&mut chosen, &config, model("set_model", "one", "One", None)).unwrap();
        let router = chosen.servers[1].clone();
        let mine = &router.models["mine"];
        assert_eq!(
            (mine.label.as_str(), mine.tokens, mine.added),
            ("Mine", None, true)
        );
        assert!(!router.models["one"].added);
        assert_eq!(
            router.shown,
            Some(["mine".into()].into()),
            "it was added to be used"
        );
        make(&mut chosen, &config, model("set_model", "one", "", None)).unwrap();
        make(&mut chosen, &config, model("drop_model", "mine", "", None)).unwrap();
        assert_eq!(chosen, with_router());
    }

    #[test]
    fn the_servers_of_the_environment_stay_and_others_come_after() {
        let config = Config {
            servers: vec!["http://env/v1".into()],
            ..config()
        };
        let mut chosen = Chosen::default();
        make(&mut chosen, &config, add("box:1", &nothing())).unwrap();
        assert_eq!(
            asked(&chosen, &config),
            ["http://env/v1", "http://box:1/v1"]
        );
        let change = |at: &str| json!({ "do": "change", "url": "http://env/v1", "name": "Env", "at": at, "way": nothing() });
        for refused in [
            json!({ "do": "remove", "url": "http://env/v1" }),
            change("box:2"),
        ] {
            let why = make(&mut chosen, &config, refused).unwrap_err().message;
            assert!(why.contains("FENNEC_MODEL_URL"), "{why}");
        }
        make(&mut chosen, &config, change("http://env/v1")).unwrap();
        let servers = Given::of(&config, &chosen).servers;
        assert_eq!((servers[0].name.as_str(), servers.len()), ("Env", 2));
    }

    #[test]
    fn the_user_wins_over_the_environment_and_gives_it_back() {
        let config = Config {
            image_model: "flux".into(),
            context: Some(9),
            ..config()
        };
        let mut chosen = Chosen::default();
        let given = |chosen: &Chosen| {
            let given = Given::of(&config, chosen);
            (given.image_model, given.context)
        };
        assert_eq!(given(&chosen), ("flux".into(), Some(9)));
        for (id, tokens, left) in [
            ("krea", Some(5), ("krea".into(), Some(5))),
            ("", None, ("flux".into(), Some(9))),
        ] {
            let pictures = json!({ "do": "pictures", "id": id });
            make(&mut chosen, &config, pictures).unwrap();
            let context = json!({ "do": "context", "tokens": tokens });
            make(&mut chosen, &config, context).unwrap();
            assert_eq!(given(&chosen), left);
        }
    }

    #[test]
    fn a_model_cannot_hold_nothing() {
        assert!(counted(Some(32_768)).is_ok() && counted(None).is_ok());
        assert!(counted(Some(0)).is_err() && counted(Some(MOST + 1)).is_err());
    }
}
