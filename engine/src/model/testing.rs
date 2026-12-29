//! A model server that answers what it is told to.

use std::thread::{self, JoinHandle};

use serde_json::{Value, json};

use crate::protocol::Served;
use crate::testing::serve_once;

/// A model that answers once. Gives what it was asked.
pub fn server(status: &str, body: &str) -> (Served, JoinHandle<Value>) {
    let (url, asked) = serve_once(status, body);
    let served = Served {
        url: format!("{url}/v1"),
        id: "small".into(),
        context: 1000,
        sees: false,
        settings: json!({ "chat_template_kwargs": { "enable_thinking": false } }),
    };
    let asked = thread::spawn(move || serde_json::from_slice(&asked.join().unwrap()).unwrap());
    (served, asked)
}

/// One event of an answer, with what it cost.
pub fn event(delta: &Value, ending: Option<&str>) -> String {
    let choice = json!({ "delta": delta, "finish_reason": ending });
    let usage = json!({ "prompt_tokens": 7, "completion_tokens": 2 });
    format!(
        "data: {}\n\n",
        json!({ "choices": [choice], "usage": usage })
    )
}
