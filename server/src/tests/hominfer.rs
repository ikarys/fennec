//! A Hominfer with two models, and a model server behind it that only writes prompts.

use std::sync::{Arc, Mutex};

use axum::extract::{Path, State};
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
    /// The model of the reservation.
    reserved: String,
    /// A model that is asked for loads for as long as this is true.
    slow: bool,
    /// Why nothing can be loaded, "" when it can.
    broken: String,
    /// What it was asked: `reserve glimmer`, `load glimmer`, `release`.
    asked: Vec<String>,
    /// Its own address.
    port: u16,
}

/// A running one. It goes away with it.
pub struct Hominfer {
    /// Runs it.
    _runtime: Runtime,
    /// How it is.
    now: Arc<Mutex<Now>>,
    /// Where it answers.
    pub url: String,
}

impl Hominfer {
    /// Starts one. `running` is loaded.
    pub fn new(running: &str) -> Self {
        let runtime = Runtime::new().unwrap();
        let listener = runtime
            .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let now = Arc::new(Mutex::new(Now {
            running: running.into(),
            port,
            ..Now::default()
        }));
        let router = Router::new()
            .route("/v1/models", get(models))
            .route("/api/status", get(status))
            .route("/api/leases", post(reserve))
            .route("/api/leases/{token}/renew", post(renew))
            .route("/api/leases/{token}/release", post(release))
            .route("/apply-template", post(template))
            .with_state(Arc::clone(&now));
        runtime.spawn(async move { axum::serve(listener, router).await });
        Self {
            _runtime: runtime,
            now,
            url: format!("http://127.0.0.1:{port}"),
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

    /// What it was asked, since the last time.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.now).asked)
    }
}

/// How it is, as handlers get it.
type Shared = State<Arc<Mutex<Now>>>;

async fn models(State(now): Shared) -> Json<Value> {
    let now = lock(&now);
    let model = |id: &str, name: &str, kind: &str, ready: bool| {
        let state = if ready { "ready" } else { "stopped" };
        let url = format!("http://127.0.0.1:{}/v1", now.port);
        json!({ "id": id, "name": name, "kind": kind, "state": state, "base_url": url })
    };
    Json(json!({ "data": [
        model("flux", "FLUX", "image", now.running == "qwen"),
        model("glimmer", "Glimmer", "llm", now.running == "glimmer"),
        model("qwen", "Qwen4", "llm", now.running == "qwen"),
    ] }))
}

async fn status(State(now): Shared) -> Json<Value> {
    let running = lock(&now).running.clone();
    let model = |runs: bool| json!({ "pids": if runs { vec![1] } else { vec![] }, "on_gpu": runs });
    Json(json!({ "models": {
        "flux": model(running == "qwen"), "glimmer": model(running == "glimmer"), "qwen": model(running == "qwen"),
    } }))
}

async fn reserve(State(now): Shared, Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    let mut now = lock(&now);
    let model = body["model"].as_str().unwrap();
    now.asked.push(format!("reserve {model}"));
    now.reserved = model.into();
    assert!(body["holder"].as_str().unwrap().starts_with("Fennec: "));
    (
        StatusCode::OK,
        Json(json!({ "token": "t1", "state": "queued" })),
    )
}

async fn renew(State(now): Shared, Path(token): Path<String>) -> Json<Value> {
    let mut now = lock(&now);
    assert_eq!(token, "t1");
    let model = now.reserved.clone();
    if now.running == model {
        return Json(json!({ "state": "ready" }));
    }
    if !now.broken.is_empty() {
        return Json(json!({ "state": "failed", "error": now.broken }));
    }
    if !now.slow {
        now.asked.push(format!("load {model}"));
        now.running = model;
    }
    Json(json!({ "state": "loading" }))
}

async fn release(State(now): Shared, Path(_): Path<String>) -> Json<Value> {
    lock(&now).asked.push("release".into());
    Json(json!({}))
}

/// The prompt of the model that runs, which refuses the efforts it does not have.
async fn template(State(now): Shared, Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    let (accepts, usual): (&[&str], _) = if lock(&now).running == "qwen" {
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
