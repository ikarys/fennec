//! The two tools that leave this machine: a search, and a page.

pub mod fetch;
mod outline;
pub mod public;
pub mod search;

use std::time::Duration;

/// Longest wait for an answer.
const TIMEOUT: Duration = Duration::from_secs(30);
/// Largest answer read.
const LARGEST: u64 = 5_000_000;

/// How requests are sent: a refusal is an answer, whose words are worth reading.
fn config() -> ureq::config::Config {
    ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .http_status_as_error(false)
        .user_agent("Mozilla/5.0 (compatible; agent)")
        .build()
}
