//! The MCP servers: one at an address, one that is a program, and what an agent gets from them.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use std::{fs, thread};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use fennec_engine::protocol::Report;
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::models::start;
use super::place::{Place, done, plan};

pub const MCP: &str = "/api/settings/mcp";
/// How long looking at something slow takes.
const SLOW: Duration = Duration::from_secs(30);

/// Answers a line of the protocol on its input: a server that is a program.
const PROGRAM: &str = r#"
echo "starting $KIND" >&2
while read -r line; do
  id=$(sed -n 's/.*"id":\([0-9]*\).*/\1/p' <<< "$line")
  case $line in
    *'"initialize"'*) said='{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"p","version":"1"}}' ;;
    *'"tools/list"'*) said='{"tools":[{"name":"kind","inputSchema":{"type":"object"},"annotations":{"readOnlyHint":true}}]}' ;;
    *'"tools/call"'*) said="{\"content\":[{\"type\":\"text\",\"text\":\"$KIND\"}]}" ;;
    *) continue ;;
  esac
  echo "{\"jsonrpc\":\"2.0\",\"id\":$id,\"result\":$said}"
done
"#;

/// A server at an address that wants a token. It has `look`, which only reads, and `drop`, which does not say so.
pub struct Box {
    /// Runs it.
    _runtime: Runtime,
    /// Where it answers.
    url: String,
}

impl Box {
    /// Starts one that opens with this token.
    pub fn new(token: &'static str) -> Self {
        let runtime = Runtime::new().unwrap();
        let router = Router::new().route("/v1", post(answer)).with_state(token);
        Self {
            url: start(&runtime, router),
            _runtime: runtime,
        }
    }
}

/// Its answers.
async fn answer(
    State(token): State<&'static str>,
    headers: HeaderMap,
    Json(asked): Json<Value>,
) -> Response {
    let given = headers.get("authorization").and_then(|it| it.to_str().ok());
    if given != Some(&format!("Bearer {token}")) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    speak(&asked).await
}

/// What a server says to who may speak to it.
pub async fn speak(asked: &Value) -> Response {
    let result = match asked["method"].as_str().unwrap() {
        "initialize" => json!({
            "protocolVersion": "2025-06-18",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "box", "version": "1" },
        }),
        "tools/list" => json!({ "tools": [
            { "name": "look", "description": "Looks inside.", "inputSchema": { "type": "object" },
              "annotations": { "readOnlyHint": true } },
            { "name": "drop", "inputSchema": { "type": "object" } },
        ] }),
        "tools/call" if asked["params"]["name"] == "look" => {
            let what = &asked["params"]["arguments"]["what"];
            if what == "slow" {
                tokio::time::sleep(SLOW).await;
            }
            json!({ "content": [{ "type": "text", "text": format!("a {}", what.as_str().unwrap()) }] })
        }
        "tools/call" => {
            json!({ "content": [{ "type": "text", "text": "stuck" }], "isError": true })
        }
        _ => return StatusCode::ACCEPTED.into_response(),
    };
    Json(json!({ "jsonrpc": "2.0", "id": asked["id"], "result": result })).into_response()
}

/// Makes a change that is accepted, and gives the settings it leaves.
pub fn set(place: &Place, edit: &Value) -> Value {
    let answer = place.post(MCP, edit);
    assert_eq!(answer.status, 200, "{}", answer.body);
    answer.body
}

/// Adds a server at an address.
pub fn add(place: &Place, server: &Box, token: &str) -> Value {
    let way = json!({ "by": "key", "key": token });
    let edit = json!({ "do": "add", "name": "box", "at": server.url, "way": way });
    set(place, &edit)
}

/// The next turn uses a tool, and answers what it got.
fn uses(place: &Place, tool: &'static str) {
    place.tells(move |_, hear, _| {
        let args = json!({ "what": "cat" }).as_object().unwrap().clone();
        let tool = tool.into();
        Ok(hear(Report::Call { tool, args }).unwrap().to_string())
    });
}

/// What a tool gave in a turn of a new session: its text, and whether it failed.
pub fn got(place: &Place, tool: &'static str) -> (String, bool) {
    uses(place, tool);
    let c = place.talk(&place.conversation(""), "use it");
    let said = c["messages"].as_array().unwrap().last().unwrap()["text"].as_str();
    let said: Value = serde_json::from_str(said.unwrap()).unwrap();
    (
        said["text"].as_str().unwrap().into(),
        said["failed"] == true,
    )
}

#[test]
fn a_server_lends_what_only_reads_and_what_is_ticked() {
    let (server, place) = (Box::new("s3same"), Place::new());
    let view = add(&place, &server, "s3same");
    let line = &view["servers"][0];
    assert_eq!(line["trouble"], "");
    assert_eq!(
        line["tools"],
        json!([
            { "name": "look", "about": "Looks inside.", "acts": false, "on": true },
            { "name": "drop", "about": "", "acts": true, "on": false },
        ])
    );
    assert!(!view.to_string().contains("s3same"), "{view}");

    assert_eq!(got(&place, "box__look"), ("a cat".into(), false));
    let unknown = "There is no tool named box__drop.";
    assert_eq!(got(&place, "box__drop"), (unknown.into(), true));
    set(
        &place,
        &json!({ "do": "tick", "name": "box", "tool": "drop", "on": true }),
    );
    assert_eq!(got(&place, "box__drop"), ("stuck".into(), true));
    assert_eq!(
        place.lent().last().unwrap(),
        &["box__look", "box__drop", "run_on_machine"]
    );

    set(&place, &json!({ "do": "turn", "name": "box", "on": false }));
    assert!(got(&place, "box__look").1);
    let place = place.restart();
    set(&place, &json!({ "do": "turn", "name": "box", "on": true }));
    assert_eq!(got(&place, "box__drop"), ("stuck".into(), true));
    let view = set(&place, &json!({ "do": "remove", "name": "box" }));
    assert_eq!(view["servers"], json!([]));
}

#[test]
fn who_judges_a_work_is_lent_nothing() {
    let (server, place) = (Box::new("s3same"), Place::new());
    add(&place, &server, "s3same");
    let id = place.conversation("");
    place.says(plan("", &json!([])));
    place.hand_over(&id);
    place.until(&id, |c| c["phase"] == "ready");
    place.says(done("did it"));
    place.says(r#"{"ok": true, "why": "seen"}"#);
    place.act(&id, "start", &json!({}));
    place.until(&id, |c| c["phase"] == "done");
    let lent: Vec<usize> = place.lent().iter().map(Vec::len).collect();
    // The one who works is told of the same tools from the plan on.
    assert_eq!(lent, [2, 2, 0]);
}

#[test]
fn the_tools_stay_the_same_and_what_acts_waits_for_the_plan() {
    let (server, place) = (Box::new("s3same"), Place::new());
    add(&place, &server, "s3same");
    let edit = json!({ "do": "tick", "name": "box", "tool": "drop", "on": true });
    set(&place, &edit);
    /// Uses every tool, and keeps what each one gave.
    fn uses_all(place: &Place, gave: &Arc<Mutex<Vec<Value>>>, end: String) {
        let gave = Arc::clone(gave);
        place.tells(move |_, hear, _| {
            for tool in ["box__look", "box__drop", "run_on_machine"] {
                // A command that hides something: it is refused before anybody is asked.
                let args = json!({ "what": "cat", "command": "ls\u{1b}[8m", "why": "to see" });
                let (tool, args) = (tool.into(), args.as_object().unwrap().clone());
                gave.lock()
                    .unwrap()
                    .push(hear(Report::Call { tool, args }).unwrap());
            }
            Ok(end)
        });
    }
    let gave = Arc::default();
    let id = place.conversation("");
    uses_all(&place, &gave, "hello".into());
    place.talk(&id, "a talk");
    place.says(plan("", &json!([])));
    place.act(&id, "handoff", &json!({}));
    place.until(&id, |c| c["phase"] == "ready");
    uses_all(&place, &gave, "it waits".into());
    place.talk(&id, "while the plan waits");
    uses_all(&place, &gave, done("did it"));
    place.says(r#"{"ok": true, "why": "seen"}"#);
    place.act(&id, "start", &json!({}));
    place.until(&id, |c| c["phase"] == "done");

    let lent = place.lent();
    assert_eq!(lent[0], ["box__look", "box__drop", "run_on_machine"]);
    assert!(lent[..4].iter().all(|tools| *tools == lent[0]), "{lent:?}");
    let gave = gave.lock().unwrap();
    let text = |at: usize| gave[at]["text"].as_str().unwrap();
    assert_eq!([text(0), text(3), text(6)], ["a cat"; 3]);
    assert_eq!([text(1), text(7)], ["stuck"; 2]);
    assert!(text(2).contains("control characters"), "{}", text(2));
    assert!(text(4).contains("not approved") && text(5).contains("not approved"));
    assert!(text(8).contains("nobody is there"), "{}", text(8));
}

#[test]
fn a_stop_does_not_wait_for_the_tool() {
    let (server, place) = (Box::new("s3same"), Place::new());
    add(&place, &server, "s3same");
    let id = place.conversation("");
    place.tells(|_, hear, stop| {
        let args = json!({ "what": "slow" }).as_object().unwrap().clone();
        hear(Report::Printed {
            text: "asking".into(),
        });
        let tool = "box__look".into();
        let given = hear(Report::Call { tool, args }).unwrap();
        assert!(stop.is_set());
        Err(given["text"].as_str().unwrap().into())
    });
    let started = Instant::now();
    place.act(&id, "messages", &json!({ "text": "look" }));
    while place.lent().is_empty() {
        thread::sleep(Duration::from_millis(10));
    }
    thread::sleep(Duration::from_millis(200));
    place.act(&id, "stop", &json!({}));
    let c = place.rest(&id);
    assert_eq!(c["messages"][1]["text"], "Stopped.");
    assert!(started.elapsed() < SLOW);
}

#[test]
fn what_goes_wrong_is_told_to_the_user_and_not_to_the_agent() {
    let (server, place) = (Box::new("s3same"), Place::new());
    let trouble = |view: &Value| view["servers"][0]["trouble"].as_str().unwrap().to_owned();
    let refused = add(&place, &server, "wrong");
    assert!(trouble(&refused).contains("401"), "{refused}");
    set(&place, &json!({ "do": "remove", "name": "box" }));

    assert_eq!(trouble(&add(&place, &server, "s3same")), "");
    drop(server);
    let (said, failed) = got(&place, "box__look");
    assert!(failed && said.starts_with("box does not answer."), "{said}");
    assert_ne!(trouble(&place.get(MCP).body), "");

    let way = json!({ "by": "nothing" });
    let edit = json!({ "do": "add", "name": "none", "at": "/no/such/program", "way": way });
    let view = set(&place, &edit);
    let why = view["servers"][1]["trouble"].as_str().unwrap();
    assert!(why.starts_with("/no/such/program cannot start"), "{why}");
    assert_eq!(place.post(MCP, &edit).status, 409);
}

#[test]
fn the_servers_of_claude_code_are_taken_at_once() {
    let place = Place::new();
    let home = place.project().parent().unwrap().to_owned();
    fs::write(home.join("server.sh"), PROGRAM).unwrap();
    // What it says is read after it left.
    let broken = "setsid sh -c 'sleep 0.2; echo no such key' >&2 </dev/null & sleep 0.1; exit 1";
    fs::write(home.join("broken.sh"), broken).unwrap();
    let program = |name: &str| {
        let path = home.join(name);
        json!({ "command": "bash", "args": [path], "env": { "KIND": "s3same" } })
    };
    let servers = json!({ "good": program("server.sh"), "bad": program("broken.sh") });
    let settings = json!({ "mcpServers": servers, "other": 1 }).to_string();
    fs::write(home.join(".claude.json"), settings).unwrap();
    assert_eq!(place.get(MCP).body["found"], json!(["bad", "good"]));

    let view = set(&place, &json!({ "do": "import" }));
    assert_eq!(view["found"], json!([]));
    assert!(!view.to_string().contains("s3same"), "{view}");
    let why = view["servers"][0]["trouble"].as_str().unwrap();
    assert!(why.ends_with("no such key"), "{why}");
    assert_eq!(view["servers"][1]["trouble"], "");
    assert_eq!(got(&place, "good__kind"), ("s3same".into(), false));
}
