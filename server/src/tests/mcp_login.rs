//! The login of the user to an MCP server, from the button to the renewal of what it left.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use axum::extract::{Form, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::mcp::{MCP, got, set, speak};
use super::models::start;
use super::place::Place;
use crate::store::lock;

/// Where the page is.
const ORIGIN: &str = "http://127.0.0.1:4780";

/// How the server with a login is.
#[derive(Default)]
struct Now {
    /// It lets nobody register.
    shut: bool,
    /// Its tokens are to be renewed at each request.
    brief: bool,
    /// It renews nothing any more.
    over: bool,
    /// The tokens that open it.
    good: HashSet<String>,
    /// How many tokens it gave.
    given: usize,
    /// What was asked to register, and for tokens.
    asked: Vec<Value>,
}

/// How it is, as handlers get it.
type Shared = Arc<Mutex<Now>>;

/// A server that asks who is there, with its login page.
struct Guarded {
    /// Runs it.
    _runtime: Runtime,
    /// Where it answers.
    url: String,
    /// How it is.
    now: Shared,
}

impl Guarded {
    /// Starts one.
    fn new(now: Now) -> Self {
        let runtime = Runtime::new().unwrap();
        let now = Shared::new(now.into());
        let router = Router::new()
            .route("/v1", post(answer))
            .route("/.well-known/oauth-protected-resource", get(resource))
            .route("/.well-known/oauth-authorization-server", get(metadata))
            .route("/register", post(register))
            .route("/token", post(token))
            .with_state(Arc::clone(&now));
        Self {
            url: start(&runtime, router),
            _runtime: runtime,
            now,
        }
    }

    /// Adds it to the servers, opened this way.
    fn add(&self, place: &Place, way: &Value) -> Value {
        let edit = json!({ "do": "add", "name": "box", "at": self.url, "way": way });
        set(place, &edit)["servers"][0].clone()
    }
}

/// The address of the server, as it was asked.
fn base(headers: &HeaderMap) -> String {
    format!("http://{}", headers[header::HOST].to_str().unwrap())
}

async fn answer(
    State(now): State<Shared>,
    headers: HeaderMap,
    Json(asked): Json<Value>,
) -> Response {
    let given = headers.get(header::AUTHORIZATION);
    let given = given.and_then(|it| it.to_str().ok()?.strip_prefix("Bearer "));
    if !given.is_some_and(|token| lock(&now).good.contains(token)) {
        let more = format!("{}/.well-known/oauth-protected-resource", base(&headers));
        let asks = format!("Bearer resource_metadata=\"{more}\"");
        return (StatusCode::UNAUTHORIZED, [("www-authenticate", asks)]).into_response();
    }
    speak(&asked).await
}

async fn resource(headers: HeaderMap) -> Json<Value> {
    let base = base(&headers);
    let resource = format!("{base}/v1");
    Json(
        json!({ "resource": resource, "authorization_servers": [base], "scopes_supported": ["look"] }),
    )
}

async fn metadata(headers: HeaderMap) -> Json<Value> {
    let base = base(&headers);
    Json(json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/authorize"),
        "token_endpoint": format!("{base}/token"),
        "registration_endpoint": format!("{base}/register"),
        "response_types_supported": ["code"],
        "code_challenge_methods_supported": ["S256"],
    }))
}

async fn register(State(now): State<Shared>, Json(asked): Json<Value>) -> Response {
    let mut now = lock(&now);
    if now.shut {
        return (StatusCode::FORBIDDEN, "ask us first").into_response();
    }
    let uris = asked["redirect_uris"].clone();
    now.asked.push(asked);
    // Some servers give a secret to who asked for none: nothing is renewed without it.
    let made = json!({ "client_id": "made", "client_secret": "s3cret", "redirect_uris": uris });
    (StatusCode::CREATED, Json(made)).into_response()
}

async fn token(
    State(now): State<Shared>,
    headers: HeaderMap,
    Form(asked): Form<HashMap<String, String>>,
) -> Response {
    let mut now = lock(&now);
    let renews = asked["grant_type"] == "refresh_token";
    let proven = headers.contains_key(header::AUTHORIZATION);
    let good = if renews {
        proven && !now.over && asked["refresh_token"] == "again"
    } else {
        proven && asked["code"] == "c0de" && asked.contains_key("code_verifier")
    };
    now.asked.push(json!(asked));
    if !good {
        let why = json!({ "error": "invalid_grant" });
        return (StatusCode::BAD_REQUEST, Json(why)).into_response();
    }
    now.given += 1;
    let token = format!("t0ken-{}", now.given);
    now.good = [token.clone()].into();
    let lasts = if now.brief { 0 } else { 3600 };
    let given = json!({
        "access_token": token, "token_type": "Bearer", "expires_in": lasts, "refresh_token": "again",
    });
    Json(given).into_response()
}

/// What the login page is asked, by name. It is opened by the button.
fn connect(place: &Place) -> HashMap<String, String> {
    let asked = json!({ "name": "box", "origin": ORIGIN });
    let answer = place.post(&format!("{MCP}/connect"), &asked);
    assert_eq!(answer.status, 200, "{}", answer.body);
    let page = answer.body["page"].as_str().unwrap().parse().unwrap();
    let asked = axum::extract::Query::try_from_uri(&page);
    asked.unwrap().0
}

/// The browser comes back with this.
fn back(place: &Place, with: &str) -> (u16, Value) {
    let address = json!({ "address": format!("{ORIGIN}/?{with}") });
    let answer = place.post(&format!("{MCP}/finish"), &address);
    (answer.status, answer.body)
}

/// Logs in, and gives the server as it is then.
fn log_in(place: &Place) -> Value {
    let state = &connect(place)["state"];
    let (status, view) = back(place, &format!("code=c0de&state={state}"));
    assert_eq!(status, 200, "{view}");
    view["servers"][0].clone()
}

/// The server as the settings show it.
fn line(place: &Place) -> Value {
    place.get(MCP).body["servers"][0].clone()
}

#[test]
fn a_login_needs_nothing_from_the_user_and_outlives_a_restart() {
    let (server, place) = (Guarded::new(Now::default()), Place::new());
    let asks = server.add(&place, &json!({ "by": "nothing" }));
    assert_eq!(asks["login"], "needed");
    assert_eq!(asks["trouble"], "It asks you to log in");

    let asked = connect(&place);
    assert_eq!(asked["client_id"], "made");
    assert_eq!(asked["redirect_uri"], format!("{ORIGIN}/"));
    assert_eq!(asked["code_challenge_method"], "S256");
    assert_eq!(asked["scope"], "look");
    let registered = lock(&server.now).asked[0].clone();
    assert_eq!(registered["client_name"], "Fennec");
    assert_eq!(registered["token_endpoint_auth_method"], "none");

    assert_eq!(back(&place, "code=c0de&state=forged").0, 404);
    let with = format!("code=c0de&state={}", asked["state"]);
    let (status, view) = back(&place, &with);
    assert_eq!(status, 200, "{view}");
    assert_eq!(view["servers"][0]["login"], "done");
    assert_eq!(view["servers"][0]["trouble"], "");
    assert_eq!(view["servers"][0]["form"]["by"], "login");
    assert_eq!(back(&place, &with).0, 404, "it only serves once");
    for secret in ["t0ken", "again", "s3cret"] {
        assert!(!view.to_string().contains(secret), "{view}");
    }
    assert_eq!(got(&place, "box__look"), ("a cat".into(), false));

    let place = place.restart();
    assert_eq!(line(&place)["login"], "done");
    assert_eq!(got(&place, "box__look"), ("a cat".into(), false));
    assert_eq!(lock(&server.now).given, 1);

    let edit = json!({ "do": "disconnect", "name": "box" });
    let left = set(&place, &edit)["servers"][0].clone();
    assert_eq!(left["login"], "needed");
    assert!(got(&place, "box__look").1);
}

#[test]
fn what_a_login_left_is_renewed_until_the_server_says_no() {
    let now = Now {
        brief: true,
        ..Now::default()
    };
    let (server, place) = (Guarded::new(now), Place::new());
    server.add(&place, &json!({ "by": "nothing" }));
    assert_eq!(log_in(&place)["login"], "done");
    let place = place.restart();
    let before = lock(&server.now).given;
    assert_eq!(got(&place, "box__look"), ("a cat".into(), false));
    assert!(lock(&server.now).given > before);

    lock(&server.now).over = true;
    let (said, failed) = got(&place, "box__look");
    assert!(
        failed && said.starts_with("box wants the user to log in."),
        "{said}"
    );
    assert_eq!(line(&place)["login"], "needed");
    lock(&server.now).over = false;
    assert_eq!(log_in(&place)["login"], "done");
}

#[test]
fn a_server_that_lets_nobody_register_takes_an_id_of_the_user() {
    let now = Now {
        shut: true,
        ..Now::default()
    };
    let (server, place) = (Guarded::new(now), Place::new());
    server.add(&place, &json!({ "by": "nothing" }));
    let asked = json!({ "name": "box", "origin": ORIGIN });
    let refused = place.post(&format!("{MCP}/connect"), &asked);
    let why = refused.body["error"].as_str().unwrap();
    assert_eq!(refused.status, 502);
    assert!(why.contains("client ID") && why.contains(ORIGIN), "{why}");

    let way =
        json!({ "by": "login", "client": "mine", "secret": "s3cret", "scopes": "read write" });
    let edit = json!({ "do": "change", "name": "box", "to": "box", "at": server.url, "way": way });
    let view = set(&place, &edit);
    assert_eq!(view["servers"][0]["form"]["client"], "mine");
    assert!(!view.to_string().contains("s3cret"), "{view}");
    let asked = connect(&place);
    assert_eq!(asked["client_id"], "mine");
    assert_eq!(asked["scope"], "read write");
    assert_eq!(log_in(&place)["login"], "done");
}

#[test]
fn a_login_the_user_gives_up_says_so() {
    let (server, place) = (Guarded::new(Now::default()), Place::new());
    server.add(&place, &json!({ "by": "nothing" }));
    let state = &connect(&place)["state"];
    let (status, said) = back(&place, &format!("error=access_denied&state={state}"));
    assert_eq!(status, 502);
    assert_eq!(said["error"], "box did not log you in: access_denied");
    assert_eq!(line(&place)["login"], "needed");

    let away = json!({ "name": "box", "origin": "https://evil.example" });
    assert_eq!(place.post(&format!("{MCP}/connect"), &away).status, 400);
    let way = json!({ "by": "key", "key": "wrong" });
    let edit = json!({ "do": "change", "name": "box", "to": "box", "at": server.url, "way": way });
    let wrong = set(&place, &edit)["servers"][0].clone();
    assert_eq!(wrong["login"], "none");
    assert_eq!(wrong["trouble"], "It refuses the key it is given");
}
