//! What Fennec says to Codex: the requests of its `app-server`, one JSON line each.

use fennec_core::mcp::Lent;
use fennec_engine::protocol::Returned;
use serde_json::{Value, json};

use crate::engine::Ask;
use crate::engine::agent::session::From;
use crate::engine::codex::command::PROFILE;
use crate::engine::sandbox::WORK;

/// The number of the greeting: the answer to a request has the same one.
pub const HELLO: u64 = 1;
/// The number of what opens the session.
pub const OPEN: u64 = 2;
/// The number of what starts a turn.
pub const TURN: u64 = 3;
/// The number of the first message said during a turn.
pub const FIRST_WORDS: u64 = 4;

/// A request.
fn request(id: u64, method: &str, params: Value) -> Value {
    json!({ "id": id, "method": method, "params": params })
}

/// What it is told first.
pub fn hello() -> Value {
    let client =
        json!({ "name": "fennec", "title": "Fennec", "version": env!("CARGO_PKG_VERSION") });
    // The lent tools and the walls by name are still experimental there.
    let can = json!({ "experimentalApi": true, "requestAttestation": false });
    request(
        HELLO,
        "initialize",
        json!({ "clientInfo": client, "capabilities": can }),
    )
}

/// What ends the greeting.
pub fn greeted() -> Value {
    json!({ "method": "initialized" })
}

/// Asks for its models.
pub fn models() -> Value {
    request(OPEN, "model/list", json!({}))
}

/// Opens the session of a turn. One that goes on keeps the lent tools it was started with: it takes no others.
pub fn open(ask: &Ask<'_>, rules: &str, from: &From) -> Value {
    let mut params = json!({
        "cwd": WORK,
        "permissions": PROFILE,
        "model": ask.model.id,
        "developerInstructions": rules,
    });
    let method = match from {
        From::Nothing => {
            params["dynamicTools"] = described(ask.lent);
            "thread/start"
        }
        From::Session(session) => {
            params["threadId"] = json!(session);
            params["excludeTurns"] = json!(true);
            "thread/resume"
        }
        From::Point { session, at } => {
            params["threadId"] = json!(session);
            params["lastTurnId"] = json!(at);
            params["excludeTurns"] = json!(true);
            "thread/fork"
        }
    };
    request(OPEN, method, params)
}

/// The lent tools, as it takes them.
fn described(lent: &[Lent]) -> Value {
    let tools = lent.iter().map(|one| {
        json!({
            "type": "function",
            "name": one.name,
            "description": one.about,
            "inputSchema": one.takes,
        })
    });
    tools.collect()
}

/// What the user says, in a request.
fn input(text: &str) -> Value {
    json!([{ "type": "text", "text": text }])
}

/// Starts a turn.
pub fn turn(thread: &str, text: &str, effort: &str) -> Value {
    let mut params = json!({ "threadId": thread, "input": input(text), "summary": "auto" });
    if !effort.is_empty() {
        params["effort"] = json!(effort);
    }
    request(TURN, "turn/start", params)
}

/// Has the session summed up.
pub fn sum_up(thread: &str) -> Value {
    request(TURN, "thread/compact/start", json!({ "threadId": thread }))
}

/// Says something during a turn.
pub fn steer(id: u64, thread: &str, turn: &str, text: &str) -> Value {
    request(
        id,
        "turn/steer",
        json!({ "threadId": thread, "expectedTurnId": turn, "input": input(text) }),
    )
}

/// Gives what a lent tool gave.
pub fn given(id: &Value, returned: &Returned) -> Value {
    let mut content = vec![json!({ "type": "inputText", "text": returned.text })];
    content.extend(returned.picture.as_ref().map(|shot| {
        json!({ "type": "inputImage", "imageUrl": format!("data:{};base64,{}", shot.mime, shot.data) })
    }));
    json!({ "id": id, "result": { "contentItems": content, "success": !returned.failed } })
}

/// Refuses what it asks: nobody is there to say yes.
pub fn refused(id: &Value) -> Value {
    json!({ "id": id, "error": { "code": -32601, "message": "Not here." } })
}
