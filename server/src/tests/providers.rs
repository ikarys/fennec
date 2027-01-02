//! A model server that wants a key: how it is set, and how the agent uses it without ever having the key.

use std::fs;
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Redirect;
use axum::routing::{any, get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::models::{Swap, start};
use super::place::{Place, log};
use super::settings::{MODELS, all, set};
use crate::store::lock;

/// The key it wants.
const KEY: &str = "sk-hush";

/// What it was asked, with a good key.
type Heard = Arc<Mutex<Vec<Value>>>;

/// A server that only answers who has the key. It gives `big` and `small`, and refuses the words of the others.
struct Locked {
    /// Runs it.
    _runtime: Runtime,
    /// Where it answers.
    url: String,
    /// What it was asked.
    heard: Heard,
}

impl Locked {
    /// Starts one.
    fn new() -> Self {
        let (runtime, heard) = (Runtime::new().unwrap(), Heard::default());
        let router = Router::new()
            .route("/v1/models", get(list))
            .route("/v1/chat/completions", post(answer))
            .route("/apply-template", post(template))
            .fallback(any(|| async { "the bills of the account" }))
            .with_state(Arc::clone(&heard));
        Self {
            url: start(&runtime, router),
            _runtime: runtime,
            heard,
        }
    }

    /// The change that adds it, with this key.
    fn add(&self, key: &str) -> Value {
        let way = json!({ "by": "key", "key": key });
        json!({ "do": "add", "name": "Box", "at": self.url, "way": way })
    }

    /// The change that adds it, with this key in a header of its own.
    fn add_in_header(&self, key: &str) -> Value {
        let way =
            json!({ "by": "headers", "headers": [{ "name": "x-litellm-api-key", "value": key }] });
        json!({ "do": "add", "name": "Box", "at": self.url, "way": way })
    }

    /// The change that offers one of its models, or not.
    fn offer(&self, id: &str, on: bool) -> Value {
        json!({ "do": "offer", "url": self.url, "id": id, "on": on })
    }
}

/// Whether a request has the key, in the usual header or only in the one of LiteLLM.
fn opens(headers: &HeaderMap) -> bool {
    match headers.get("authorization") {
        Some(given) => given == &format!("Bearer {KEY}"),
        None => headers
            .get("x-litellm-api-key")
            .is_some_and(|given| given == KEY),
    }
}

async fn list(headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    let model = |id: &str| json!({ "id": id, "context_length": 64_000 });
    let list = json!({ "data": [model("big"), model("small")] });
    opens(&headers)
        .then_some(Json(list))
        .ok_or(StatusCode::UNAUTHORIZED)
}

async fn answer(
    State(heard): State<Heard>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, String) {
    if !opens(&headers) {
        return (StatusCode::UNAUTHORIZED, "no".into());
    }
    if body["max_tokens"] != Value::Null {
        let why = "Use 'max_completion_tokens' instead.";
        return (StatusCode::BAD_REQUEST, why.into());
    }
    lock(&heard).push(body);
    (StatusCode::OK, "data: hello\n\n".into())
}

/// How its models think: it does not say, and notes who was asked about.
async fn template(State(heard): State<Heard>, Json(body): Json<Value>) -> StatusCode {
    lock(&heard).push(json!({ "probed": body["model"] }));
    StatusCode::NOT_FOUND
}

/// The line of a server in the settings.
fn line(view: &Value, name: &str) -> Value {
    let mut lines = view["servers"].as_array().unwrap().iter();
    lines.find(|line| line["name"] == name).unwrap().clone()
}

/// Asks for something, as a program of the sandbox does. Gives the status and the text.
fn ask(url: &str) -> (u16, String) {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .into();
    let body = json!({ "model": "big", "max_tokens": 5 });
    let mut answer = agent.post(url).send_json(body).unwrap();
    let text = answer.body_mut().read_to_string().unwrap();
    (answer.status().as_u16(), text)
}

#[test]
fn the_agent_uses_a_model_that_has_a_key_and_never_sees_the_key() {
    let server = Locked::new();
    the_agent_never_sees_the_key(&server, &server.add(KEY));
}

#[test]
fn the_agent_uses_a_model_that_has_its_key_in_a_header_and_never_sees_it() {
    let server = Locked::new();
    the_agent_never_sees_the_key(&server, &server.add_in_header(KEY));
}

/// Adds the server with this change, and has the agent use one of its models.
fn the_agent_never_sees_the_key(server: &Locked, add: &Value) {
    let near = Swap::new("qwen");
    let place = Place::with_models(&near.url);
    set(&place, MODELS, add);
    set(&place, MODELS, &server.offer("big", true));
    let id = place.conversation("");
    place.act(&id, "settings", &json!({ "model": "big" }));
    let doors = place.doors();
    place.does(move |_, _| {
        let door = lock(&doors).last().unwrap().clone();
        assert_eq!(
            ask(&format!("{door}/chat/completions")),
            (200, "data: hello\n\n".into())
        );
        let (status, text) = ask(&format!("{door}/account/bills"));
        assert!(status == 404 && !text.contains("bills"), "{text}");
        Ok(door)
    });
    let c = place.talk(&id, "hi");
    let door = log(&c).pop().unwrap().to_owned();
    assert!(door.contains("/relay/") && !door.contains(KEY), "{door}");
    let mut heard = lock(&server.heard).clone();
    heard.retain(|body| body["probed"].is_null());
    assert_eq!(
        heard,
        [json!({ "model": "big", "max_completion_tokens": 5 })]
    );
    let (status, _) = ask(&format!("{door}/chat/completions"));
    assert_eq!(status, 403, "the turn is over");
}

#[test]
fn a_key_is_kept_and_never_shown() {
    let (near, server) = (Swap::new("qwen"), Locked::new());
    let place = Place::with_models(&near.url);
    let view = set(&place, MODELS, &server.add("wrong"));
    let box_ = line(&view, "Box");
    assert_eq!(box_["standing"], "It refuses the key it is given");
    let change = |way: &Value| json!({ "do": "change", "url": server.url, "name": "Box", "at": server.url, "way": way });
    let view = set(&place, MODELS, &change(&json!({ "by": "nothing" })));
    assert_eq!(line(&view, "Box")["standing"], "It asks for a key");
    let view = set(&place, MODELS, &change(&json!({ "by": "key", "key": KEY })));
    let box_ = line(&view, "Box");
    assert_eq!(box_["standing"], "2 models, 0 in the menus");
    assert_eq!(
        (&box_["by"], &box_["trouble"]),
        (&json!("key"), &json!(false))
    );
    assert!(!view.to_string().contains(KEY));
    let place = place.restart();
    let view = place.get(MODELS).body;
    assert_eq!(line(&view, "Box"), box_, "it is kept");
    assert!(!view.to_string().contains(KEY));
}

#[test]
fn a_header_is_kept_and_only_its_name_is_shown() {
    let (near, server) = (Swap::new("qwen"), Locked::new());
    let place = Place::with_models(&near.url);
    let view = set(&place, MODELS, &server.add_in_header("wrong"));
    let standing = line(&view, "Box")["standing"].clone();
    assert_eq!(standing, "It refuses the headers it is given");
    let change = |value: &str| json!({ "do": "change", "url": server.url, "name": "Box", "at": server.url, "way": server.add_in_header(value)["way"] });
    set(&place, MODELS, &change(KEY));
    let view = set(&place, MODELS, &change(""));
    let box_ = line(&view, "Box");
    assert_eq!(box_["standing"], "2 models, 0 in the menus");
    assert_eq!(
        (&box_["by"], &box_["kept"]),
        (&json!("headers"), &json!(["x-litellm-api-key"]))
    );
    let place = place.restart();
    let view = place.get(MODELS).body;
    assert_eq!(line(&view, "Box"), box_, "it is kept");
    assert!(!view.to_string().contains(KEY));
}

#[test]
fn a_header_does_not_follow_a_server_that_sends_elsewhere() {
    let (near, runtime) = (Swap::new("qwen"), Runtime::new().unwrap());
    let asked = Arc::new(Mutex::new(0));
    let count = Arc::clone(&asked);
    let elsewhere = start(
        &runtime,
        Router::new().fallback(any(move || async move { *lock(&count) += 1 })),
    );
    let to = format!("{elsewhere}/models");
    let away = get(move || async move { Redirect::temporary(&to) });
    let url = start(&runtime, Router::new().route("/v1/models", away));
    let place = Place::with_models(&near.url);
    let way = json!({ "by": "headers", "headers": [{ "name": "X-Key", "value": KEY }] });
    let add = json!({ "do": "add", "name": "Box", "at": url, "way": way });
    let view = set(&place, MODELS, &add);
    assert_eq!(line(&view, "Box")["trouble"], true);
    assert_eq!(*lock(&asked), 0);
}

#[test]
fn the_models_of_a_server_with_a_key_are_ticked_one_by_one() {
    let (near, server) = (Swap::new("qwen"), Locked::new());
    let place = Place::with_models(&near.url);
    let menu = || place.get("/api/mind").body["models"].clone();
    set(&place, MODELS, &server.add(KEY));
    assert_eq!(all(&menu()), ["glimmer", "qwen"]);
    set(&place, MODELS, &server.offer("small", true));
    let picks = menu();
    assert_eq!(all(&picks), ["glimmer", "qwen", "small"]);
    assert_eq!(picks[2]["label"], "small · Box");
    let probed = lock(&server.heard).clone();
    assert_eq!(
        probed,
        [json!({ "probed": "small" })],
        "only what is offered is asked about"
    );
    let own = json!({ "do": "set_model", "url": server.url, "id": "small", "label": "Little", "tokens": 9000 });
    let view = set(&place, MODELS, &own);
    let small = line(&view, "Box")["models"][1].clone();
    assert_eq!(
        (&small["label"], &small["holds"]),
        (&json!("Little"), &json!(9000))
    );
    let added = json!({ "do": "add_model", "url": server.url, "id": "secret", "label": "", "tokens": null });
    let view = set(&place, MODELS, &added);
    assert_eq!(line(&view, "Box")["models"][2]["standing"], "Added by hand");
    assert_eq!(all(&menu()), ["glimmer", "qwen", "small", "secret"]);
    let id = place.conversation("");
    place.act(&id, "settings", &json!({ "model": "small" }));
    let status = place.get(&format!("/api/status?session={id}")).body;
    assert_eq!(status["context"], 9000);
}

#[test]
fn a_name_two_servers_offer_says_who_gives_it() {
    let (near, other) = (Swap::new("qwen"), Swap::new("glimmer"));
    let place = Place::with_models(&near.url);
    let add = json!({ "do": "add", "name": "Other", "at": other.url, "way": { "by": "nothing" } });
    let view = set(&place, MODELS, &add);
    let glimmer = &line(&view, "Other")["models"][0];
    let said = format!("Given by {}, which is before", near.url);
    assert_eq!(
        (&glimmer["id"], &glimmer["standing"]),
        (&json!("glimmer"), &json!(said))
    );
}

#[test]
fn a_server_kept_as_an_address_alone_is_still_read() {
    let near = Swap::new("qwen");
    let place = Place::with_models("http://127.0.0.1:9/v1");
    let file = place
        .project()
        .parent()
        .unwrap()
        .with_file_name("data/models.json");
    let kept = json!({ "servers": [near.url], "hidden": ["glimmer"] });
    fs::write(file, kept.to_string()).unwrap();
    let place = place.restart();
    assert_eq!(all(&place.get("/api/mind").body["models"]), ["qwen"]);
}
