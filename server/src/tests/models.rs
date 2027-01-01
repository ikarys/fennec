//! Two model servers: one that swaps its models when a request names another, and one that only gives a name.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use crate::store::lock;

/// How it is now.
#[derive(Debug, Default)]
struct Now {
    /// The model that runs, "" for none.
    running: String,
    /// A model that is asked for loads for as long as this is true.
    slow: bool,
    /// Why nothing can be loaded, "" when it can.
    broken: String,
    /// It no longer answers.
    gone: bool,
    /// The models it had to load.
    loaded: Vec<String>,
}

/// One that swaps: `glimmer`, `qwen` and `flux`, which makes pictures. It goes away with it.
pub struct Swap {
    /// Runs it.
    _runtime: Runtime,
    /// How it is.
    now: Arc<Mutex<Now>>,
    /// Where it answers.
    pub url: String,
}

impl Swap {
    /// Starts one. `running` is loaded.
    pub fn new(running: &str) -> Self {
        let runtime = Runtime::new().unwrap();
        let now = Arc::new(Mutex::new(Now {
            running: running.into(),
            ..Now::default()
        }));
        let router = Router::new()
            .route("/v1/models", get(models))
            .route("/v1/chat/completions", post(answer))
            .route("/upstream/{model}/apply-template", post(template))
            .with_state(Arc::clone(&now));
        let url = start(&runtime, router);
        Self {
            _runtime: runtime,
            now,
            url,
        }
    }

    /// Loading takes time, or no longer does.
    pub fn slow(&self, slow: bool) {
        lock(&self.now).slow = slow;
    }

    /// Nothing can be loaded any more.
    pub fn breaks(&self, why: &str) {
        lock(&self.now).broken = why.into();
    }

    /// It answers nothing any more.
    pub fn leaves(&self) {
        lock(&self.now).gone = true;
    }

    /// What it had to load, since the last time.
    pub fn loaded(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.now).loaded)
    }
}

/// Starts one that gives the name `script` and nothing else, for as long as `away` is false.
pub fn plain(runtime: &Runtime, away: Arc<AtomicBool>) -> String {
    let list = move || async move {
        if away.load(Ordering::Relaxed) {
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }
        Ok(Json(json!({ "data": [{ "id": "script" }] })))
    };
    start(runtime, Router::new().route("/v1/models", get(list)))
}

/// Puts a server on a port of its own. Gives the address of its API.
pub fn start(runtime: &Runtime, router: Router) -> String {
    let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"));
    let listener = listener.unwrap();
    let port = listener.local_addr().unwrap().port();
    runtime.spawn(async move { axum::serve(listener, router).await });
    format!("http://127.0.0.1:{port}/v1")
}

/// How it is, as handlers get it.
type Shared = State<Arc<Mutex<Now>>>;

async fn models(State(now): Shared) -> Result<Json<Value>, StatusCode> {
    let now = lock(&now);
    if now.gone {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    let model = |id: &str, name: &str, gives: &str| {
        let state = if now.running == id {
            "loaded"
        } else {
            "unloaded"
        };
        json!({
            "id": id, "name": name, "status": { "value": state },
            "meta": { "llamaswap": { "type": "model" } },
            "architecture": { "input_modalities": ["text"], "output_modalities": [gives] },
        })
    };
    Ok(Json(json!({ "data": [
        model("flux", "FLUX", "image"), model("glimmer", "Glimmer", "text"), model("qwen", "Qwen4", "text"),
    ] })))
}

/// Loads the model that is named, then answers.
async fn answer(State(now): Shared, Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    while lock(&now).slow {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let mut now = lock(&now);
    if !now.broken.is_empty() {
        let error = json!({ "error": { "message": now.broken } });
        return (StatusCode::BAD_GATEWAY, Json(error));
    }
    let model = body["model"].as_str().unwrap();
    if now.running != model {
        now.loaded.push(model.into());
        now.running = model.into();
    }
    (StatusCode::OK, Json(json!({ "choices": [] })))
}

/// The prompt of the model that runs, which refuses the efforts it does not have.
async fn template(State(now): Shared, Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    let running = lock(&now).running.clone();
    assert_eq!(body["model"], running.as_str(), "looking loads nothing");
    let (accepts, usual): (&[&str], _) = if running == "qwen" {
        (&["off", "low", "high", "xhigh"], "high")
    } else {
        (&["low", "medium", "high", "xhigh"], "xhigh")
    };
    let given = &body["chat_template_kwargs"];
    let off = given["enable_thinking"] == false && accepts.contains(&"off");
    let effort = given["reasoning_effort"].as_str().unwrap_or(usual);
    let effort = if off { "off" } else { effort };
    if accepts.contains(&effort) {
        let prompt = format!("effort {effort}");
        (StatusCode::OK, Json(json!({ "prompt": prompt })))
    } else {
        let error = json!({ "error": { "message": "unknown effort" } });
        (StatusCode::INTERNAL_SERVER_ERROR, Json(error))
    }
}
