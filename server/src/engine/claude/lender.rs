//! Lends the tools of Fennec to Claude Code: a server of tools it reaches by its own input and output, so that nothing has
//! to listen anywhere.

use fennec_core::mcp::Lent;
use fennec_engine::protocol::{Report, Returned};
use serde_json::{Value, json};

use crate::engine::Hear;

/// A lent command that ended, and with which code: what the program says of it does not tell.
pub type Exited = Option<(String, i32)>;

/// Answers one request of the program. `None` when it asks for something else than a tool.
pub fn answer(asked: &Value, lent: &[Lent], hear: &mut Hear, exited: &mut Exited) -> Option<Value> {
    let message = (asked["subtype"] == "mcp_message").then_some(&asked["message"])?;
    let params = &message["params"];
    let result = match message["method"].as_str()? {
        "initialize" => json!({
            "protocolVersion": params["protocolVersion"],
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "fennec", "version": env!("CARGO_PKG_VERSION") },
        }),
        "tools/list" => json!({ "tools": described(lent) }),
        "tools/call" => call(params, lent, hear, exited),
        _ => json!({}),
    };
    let id = &message["id"];
    let id = if id.is_null() { &json!(0) } else { id };
    Some(json!({ "mcp_response": { "jsonrpc": "2.0", "id": id, "result": result } }))
}

/// The lent tools, as a server of tools tells them.
fn described(lent: &[Lent]) -> Value {
    let tools = lent.iter();
    tools
        .map(|one| json!({ "name": one.name, "description": one.about, "inputSchema": one.takes }))
        .collect()
}

/// Has a lent tool used. One that was not lent is not: the model can ask for anything.
fn call(params: &Value, lent: &[Lent], hear: &mut Hear, exited: &mut Exited) -> Value {
    let tool = params["name"].as_str().unwrap_or_default();
    let returned = if lent.iter().any(|one| one.name == tool) {
        let args = params["arguments"].as_object().cloned();
        hear(Report::Call {
            tool: tool.into(),
            args: args.unwrap_or_default(),
        })
        .and_then(|given| serde_json::from_value::<Returned>(given).ok())
    } else {
        None
    };
    let returned = returned.unwrap_or_else(|| Returned {
        text: format!("{tool} gave no answer."),
        failed: true,
        ..Returned::default()
    });
    *exited = returned.exit.and_then(|code| {
        let used = params["_meta"]["claudecode/toolUseId"].as_str()?;
        Some((used.to_owned(), code))
    });
    let mut content = vec![json!({ "type": "text", "text": returned.text })];
    content.extend(
        returned
            .picture
            .map(|shot| json!({ "type": "image", "data": shot.data, "mimeType": shot.mime })),
    );
    json!({ "content": content, "isError": returned.failed })
}
