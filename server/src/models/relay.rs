//! Lets the agent use a model that has a key, without the key. Its engine runs in the sandbox with everything the agent
//! runs: what it knows, the agent can read. So it is given an address of Fennec, good for one turn, and Fennec adds the
//! key on the way.

use std::collections::HashMap;
use std::io;
use std::ops::Deref;
use std::sync::{Arc, Mutex};

use crate::engine::model::Model;
use crate::key;
use crate::models::api_key::ApiKey;
use crate::store::lock;

/// Where relayed requests come in.
pub const PATH: &str = "/relay";

/// The servers that can be reached this way now, by ticket.
type Tickets = Arc<Mutex<HashMap<String, Behind>>>;

/// What is behind a ticket.
#[derive(Debug, Clone)]
pub struct Behind {
    /// The address of the API.
    pub url: String,
    /// What opens it.
    pub key: ApiKey,
}

/// The way to the servers that have a key.
#[derive(Debug)]
pub struct Relay {
    /// The port of Fennec.
    port: u16,
    /// The ones in use.
    tickets: Tickets,
}

/// A model, for as long as it is used.
#[derive(Debug)]
pub struct Pass {
    /// It, with where the agent reaches it.
    model: Model,
    /// The ticket to take back.
    ticket: Option<(Tickets, String)>,
}

impl Relay {
    /// Nothing goes through yet.
    pub fn new(port: u16) -> Self {
        Self {
            port,
            tickets: Tickets::default(),
        }
    }

    /// Makes a way to a model, until what this gives is dropped. One without a key needs none.
    pub fn lend(&self, mut model: Model) -> io::Result<Pass> {
        if model.key.is_empty() {
            return Ok(Pass {
                model,
                ticket: None,
            });
        }
        let ticket = key::random()?;
        let behind = Behind {
            url: model.url.trim_end_matches('/').into(),
            key: model.key.clone(),
        };
        lock(&self.tickets).insert(ticket.clone(), behind);
        model.relay = format!("http://127.0.0.1:{}{PATH}/{ticket}/v1", self.port);
        Ok(Pass {
            model,
            ticket: Some((Arc::clone(&self.tickets), ticket)),
        })
    }

    /// What is behind a ticket. `None` once it was taken back.
    pub fn behind(&self, ticket: &str) -> Option<Behind> {
        lock(&self.tickets).get(ticket).cloned()
    }
}

impl Deref for Pass {
    type Target = Model;

    fn deref(&self) -> &Model {
        &self.model
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        if let Some((tickets, ticket)) = &self.ticket {
            lock(tickets).remove(ticket);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(key: &str) -> Model {
        Model {
            url: "https://box/v1".into(),
            id: "one".into(),
            key: ApiKey::typed(key),
            ..Model::default()
        }
    }

    #[test]
    fn a_model_without_a_key_is_reached_where_it_is() {
        let relay = Relay::new(1);
        let pass = relay.lend(model("")).unwrap();
        assert_eq!(pass.door(), "https://box/v1");
        assert!(lock(&relay.tickets).is_empty());
    }

    #[test]
    fn a_ticket_is_good_until_the_turn_ends() {
        let relay = Relay::new(1);
        let pass = relay.lend(model("hush")).unwrap();
        let address = pass.door().to_owned();
        let ticket = address.strip_prefix("http://127.0.0.1:1/relay/").unwrap();
        let ticket = ticket.strip_suffix("/v1").unwrap();
        assert_eq!(relay.behind(ticket).unwrap().key, ApiKey::typed("hush"));
        assert_eq!(relay.behind("other").map(|one| one.url), None);
        let again = relay.lend(model("hush")).unwrap();
        assert_ne!(again.door(), address);
        drop(pass);
        assert!(relay.behind(ticket).is_none());
    }
}
