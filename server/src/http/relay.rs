//! The requests of the agent to a model that has a key: they come with a ticket, and leave with the key.

use std::sync::Arc;

use axum::body::{Body, Bytes};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use reqwest::Client;
use reqwest::redirect::Policy;
use serde_json::{Value, json};

use crate::fennec::Fennec;
use crate::models::relay::Behind;

/// Largest request: a conversation, with the pictures the agent looks at.
pub const LARGEST: usize = 64 * 1024 * 1024;

/// What can be asked through it. A key opens more than that, like the files and the bills of an account.
const CALLS: [&str; 3] = ["chat/completions", "images/generations", "images/edits"];

/// How many times a request is written again in the words of its server.
const TRIES: usize = 3;

/// What sends them. A redirection is not followed: the key is for the server it was given to.
pub fn client() -> reqwest::Result<Client> {
    Client::builder().redirect(Policy::none()).build()
}

/// Sends a request on, and gives the answer as it comes.
pub async fn pass(
    State(app): State<Arc<Fennec>>,
    Path((ticket, call)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(behind) = app.models.relay.behind(&ticket) else {
        return refusal(StatusCode::FORBIDDEN, "this address is no longer good");
    };
    if !CALLS.contains(&call.as_str()) {
        return refusal(StatusCode::NOT_FOUND, "this cannot be asked through Fennec");
    }
    let kind = headers.get(header::CONTENT_TYPE);
    let kind = kind.and_then(|kind| kind.to_str().ok()).unwrap_or_default();
    match ask(&app.relayed, &behind, &call, kind, body).await {
        Ok(answer) => answer,
        // Without its address: it says nothing the user does not see in the settings.
        Err(error) => refusal(StatusCode::BAD_GATEWAY, &error.without_url().to_string()),
    }
}

/// Asks the server. Its answer goes back a piece at a time, unless it is a complaint that can be answered.
async fn ask(
    client: &Client,
    behind: &Behind,
    call: &str,
    kind: &str,
    mut body: Bytes,
) -> reqwest::Result<Response> {
    let mut left = TRIES;
    loop {
        left -= 1;
        let asked = client
            .post(format!("{}/{call}", behind.url))
            .bearer_auth(behind.key.text())
            .header(header::CONTENT_TYPE, kind)
            .body(body.clone());
        let answer = asked.send().await?;
        let status = answer.status();
        let kind = answer.headers().get(header::CONTENT_TYPE).cloned();
        let back = if matches!(status.as_u16(), 400 | 422) {
            let complaint = answer.bytes().await?;
            let mended = reworded(&body, &String::from_utf8_lossy(&complaint));
            if let Some(next) = mended.filter(|_| left > 0) {
                body = next;
                continue;
            }
            Body::from(complaint)
        } else {
            Body::from_stream(answer.bytes_stream())
        };
        let mut back = (status, back).into_response();
        if let Some(kind) = kind {
            back.headers_mut().insert(header::CONTENT_TYPE, kind);
        }
        return Ok(back);
    }
}

/// The request without what its server complains of. Servers say they speak the same API, and each one refuses some of
/// it: what they say is a better guide than a list of who takes what. `None` when it is something else.
fn reworded(body: &[u8], complaint: &str) -> Option<Bytes> {
    let mut body: Value = serde_json::from_slice(body).ok()?;
    let mut changed = false;
    if complaint.contains("max_completion_tokens")
        && let Some(most) = body.as_object_mut()?.remove("max_tokens")
    {
        body["max_completion_tokens"] = most;
        changed = true;
    }
    if complaint.contains("reasoning_content") {
        let messages = body["messages"].as_array_mut().into_iter().flatten();
        for message in messages.filter_map(Value::as_object_mut) {
            changed |= message.remove("reasoning_content").is_some();
        }
    }
    changed.then(|| body.to_string().into())
}

/// A refusal, as the servers of this API write them.
fn refusal(status: StatusCode, why: &str) -> Response {
    let body = json!({ "error": { "message": why } });
    (status, axum::Json(body)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_written_again_in_the_words_of_its_server() {
        let body = json!({
            "max_tokens": 9,
            "messages": [{ "role": "user", "content": "hi" }, { "role": "assistant", "content": "a", "reasoning_content": "b" }],
        });
        let again = |complaint: &str| {
            let next = reworded(body.to_string().as_bytes(), complaint)?;
            serde_json::from_slice::<Value>(&next).ok()
        };
        let next = again("Use 'max_completion_tokens' instead.").unwrap();
        assert_eq!(
            (&next["max_completion_tokens"], &next["max_tokens"]),
            (&json!(9), &Value::Null)
        );
        assert_eq!(next["messages"], body["messages"]);
        let next = again("messages.1: 'reasoning_content' was unexpected").unwrap();
        assert_eq!(
            next["messages"][1],
            json!({ "role": "assistant", "content": "a" })
        );
        assert_eq!(again("no credit left"), None);
        assert!(reworded(b"--part", "max_completion_tokens").is_none());
    }
}
