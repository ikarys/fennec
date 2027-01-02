//! Small requests in JSON to the model servers.

use std::time::Duration;

use serde_json::Value;
use ureq::RequestBuilder;

use crate::models::api_key::ApiKey;

/// A server of this machine that takes longer is as good as absent.
const TIMEOUT: Duration = Duration::from_secs(3);
/// The same, on the Internet, where lists can be long.
const TIMEOUT_AWAY: Duration = Duration::from_secs(20);

/// A program of this machine takes a connection at once. Under WSL a closed port says nothing, instead of refusing.
const CONNECT: Duration = Duration::from_millis(300);
/// The same, on the Internet.
const CONNECT_AWAY: Duration = Duration::from_secs(5);

/// How a server is spoken to.
#[derive(Clone, Copy)]
pub struct Caller<'a> {
    /// What opens it.
    pub key: &'a ApiKey,
    /// It is on the Internet: it is given more time.
    pub away: bool,
}

impl Caller<'_> {
    /// Reads an address. `None` when nothing answers, when it refuses, or not in JSON.
    pub fn get(self, url: &str, parameters: &[(&str, &str)]) -> Option<Value> {
        self.read(url, parameters).ok()
    }

    /// The same. `Err` gives the status of what is not an answer, `None` when nothing came.
    pub fn read(self, url: &str, parameters: &[(&str, &str)]) -> Result<Value, Option<u16>> {
        let asked = self.opened(self.agent(self.patience()).get(url));
        let answer = asked.query_pairs(parameters.iter().copied()).call();
        let mut answer = answer.map_err(|_| None)?;
        let status = answer.status();
        if !status.is_success() {
            return Err(Some(status.as_u16()));
        }
        let read = answer.body_mut().read_json();
        read.map_err(|_| Some(status.as_u16()))
    }

    /// Posts to an address, and waits `longest` at most. Gives the status and what it answers, `null` when it is not
    /// JSON. A refusal is an answer: it says why. `None` when nothing answers.
    pub fn post(self, url: &str, body: &Value, longest: Option<Duration>) -> Option<(u16, Value)> {
        let longest = longest.unwrap_or(self.patience());
        let asked = self.opened(self.agent(longest).post(url));
        let mut answer = asked.send_json(body).ok()?;
        let status = answer.status().as_u16();
        Some((status, answer.body_mut().read_json().unwrap_or_default()))
    }

    /// How long a small request can take.
    fn patience(self) -> Duration {
        if self.away { TIMEOUT_AWAY } else { TIMEOUT }
    }

    /// Adds the key.
    fn opened<Body>(self, mut request: RequestBuilder<Body>) -> RequestBuilder<Body> {
        if let Some(headers) = request.headers_mut() {
            headers.extend(self.key.sent());
        }
        request
    }

    /// What sends them, and waits this long at most. With a key in headers of the user's choice, a redirection is not
    /// followed: only `Authorization` is known to be a secret, the others would go to the next server.
    fn agent(self, longest: Duration) -> ureq::Agent {
        let connect = if self.away { CONNECT_AWAY } else { CONNECT };
        let hops = match self.key {
            ApiKey::Bearer(_) => ureq::config::Config::default().max_redirects(),
            ApiKey::Headers(_) => 0,
        };
        ureq::Agent::config_builder()
            .max_redirects(hops)
            .timeout_global(Some(longest))
            .timeout_connect(Some(connect))
            .http_status_as_error(false)
            .build()
            .into()
    }
}
