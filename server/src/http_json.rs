//! Small requests in JSON to the programs of this machine.

use std::time::Duration;

use serde_json::Value;

/// A server of this machine that takes longer is as good as absent.
const TIMEOUT: Duration = Duration::from_secs(3);

/// A program of this machine takes a connection at once. Under WSL a closed port says nothing, instead of refusing.
const CONNECT: Duration = Duration::from_millis(300);

/// Reads an address. `None` when nothing answers, when it refuses, or not in JSON.
pub fn get(url: &str) -> Option<Value> {
    let mut answer = agent().get(url).call().ok()?;
    let read = answer.status().is_success().then(|| answer.body_mut());
    read?.read_json().ok()
}

/// Posts to an address. Gives the status and what it answers, `null` when it is not JSON. A refusal is an answer: it
/// says why. `None` when nothing answers.
pub fn post(url: &str, body: &Value) -> Option<(u16, Value)> {
    let mut answer = agent().post(url).send_json(body).ok()?;
    let status = answer.status().as_u16();
    Some((status, answer.body_mut().read_json().unwrap_or_default()))
}

/// What sends them.
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .timeout_connect(Some(CONNECT))
        .http_status_as_error(false)
        .build()
        .into()
}
