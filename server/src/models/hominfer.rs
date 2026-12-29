//! Hominfer, the program that loads and stops the models of this machine. One is reserved while it is used: nothing else
//! can then take the graphics card.

use std::thread;
use std::time::Duration;

use fennec_core::mind::{Efforts, Known};
use serde_json::{Value, json};

use crate::engine::model::Model;
use crate::http_json;
use crate::stop::Stop;

/// Seconds after which a reservation nobody renews ends: Fennec was stopped.
const KEPT_FOR: u64 = 120;
/// Time between two renewals.
const RENEW: Duration = Duration::from_secs(30);

/// Where it answers.
#[derive(Debug, Clone)]
pub struct Hominfer(pub String);

/// A model it can load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Served {
    /// What the user reads of it. Its efforts are not known here.
    pub known: Known,
    /// How it is reached once loaded.
    pub model: Model,
    /// It answers.
    pub ready: bool,
    /// Hominfer loads it. False for a server started by other means.
    pub managed: bool,
}

/// How far a reservation is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// Someone else uses the graphics card.
    Waiting,
    /// The model is being loaded.
    Loading,
    /// It answers.
    Ready,
    /// It cannot be loaded, and why.
    Failed(String),
}

/// A model reserved, until dropped.
#[derive(Debug)]
pub struct Lease {
    /// Who keeps it.
    hominfer: Hominfer,
    /// What it is known by.
    token: String,
    /// Ends the renewals.
    over: Stop,
}

impl Hominfer {
    /// The language models it can load. `None` when it does not answer.
    pub fn list(&self) -> Option<Vec<Served>> {
        let listed = http_json::get(&format!("{}/v1/models", self.0))?;
        let status = http_json::get(&format!("{}/api/status", self.0))?;
        Some(served(listed["data"].as_array()?, &status["models"]))
    }

    /// Where the model that makes pictures answers. `None` when none runs: nothing is loaded for it.
    pub fn pictures(&self) -> Option<String> {
        let listed = http_json::get(&format!("{}/v1/models", self.0))?;
        pictures(listed["data"].as_array()?)
    }

    /// Asks for a model. `None` when it does not answer, else the reservation, or why it is refused.
    pub fn reserve(&self, id: &str, holder: &str) -> Option<Result<Lease, String>> {
        let body = json!({ "model": id, "holder": holder, "ttl_s": KEPT_FOR });
        let (_, answer) = http_json::post(&format!("{}/api/leases", self.0), &body)?;
        Some(match answer["token"].as_str() {
            Some(token) => Ok(Lease {
                hominfer: self.clone(),
                token: token.into(),
                over: Stop::default(),
            }),
            None => Err(text(&answer["error"])),
        })
    }
}

impl Lease {
    /// Renews it, and tells how far it is. `None` when Hominfer no longer answers, or no longer knows it.
    pub fn look(&self) -> Option<Stage> {
        let (_, answer) = self.post("renew")?;
        Some(match answer["state"].as_str()? {
            "ready" => Stage::Ready,
            "queued" => Stage::Waiting,
            "failed" => Stage::Failed(text(&answer["error"])),
            _ => Stage::Loading,
        })
    }

    /// Keeps it for as long as this lives, whatever it is used for.
    pub fn keep(self) -> Self {
        let (hominfer, token) = (self.hominfer.clone(), self.token.clone());
        let over = self.over.clone();
        thread::spawn(move || {
            while !over.wait(RENEW) {
                hominfer.post(&token, "renew");
            }
        });
        self
    }

    /// Does something with it.
    fn post(&self, what: &str) -> Option<(u16, Value)> {
        self.hominfer.post(&self.token, what)
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.over.set();
        // One that is not heard ends by itself.
        self.post("release");
    }
}

impl Hominfer {
    /// Does something with a reservation.
    fn post(&self, token: &str, what: &str) -> Option<(u16, Value)> {
        let url = format!("{}/api/leases/{token}/{what}", self.0);
        http_json::post(&url, &json!({}))
    }
}

/// Reads what it lists, with what runs now.
fn served(listed: &[Value], running: &Value) -> Vec<Served> {
    let runs = |model: &Value| {
        let pids = running[text(&model["id"])]["pids"].as_array();
        pids.is_some_and(|pids| !pids.is_empty())
    };
    let language = listed.iter().filter(|model| model["kind"] == "llm");
    let read = language.map(|model| {
        let (id, url) = (text(&model["id"]), text(&model["base_url"]));
        let state = model["state"].as_str().unwrap_or_default();
        let up = matches!(state, "starting" | "ready");
        // The rule of Hominfer: a language model needs the graphics card, and its port.
        let gives_way = |other: &&Value| {
            other["id"] != model["id"]
                && runs(other)
                && (running[text(&other["id"])]["on_gpu"] == true
                    || port(&other["base_url"]) == port(&model["base_url"]))
        };
        let others = listed.iter().filter(gives_way);
        Served {
            known: Known {
                id: id.clone(),
                label: text(&model["name"]),
                efforts: Efforts::default(),
                up,
                stops: if up {
                    Vec::new()
                } else {
                    others.map(|other| text(&other["name"])).collect()
                },
            },
            ready: state == "ready",
            managed: true,
            model: Model { url, id },
        }
    });
    read.collect()
}

/// A text, "" when it is something else.
fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}

/// The machine and the port of an address.
fn port(url: &Value) -> Option<&str> {
    url.as_str()?.split('/').nth(2)
}

/// Where the one that makes pictures and runs answers.
fn pictures(listed: &[Value]) -> Option<String> {
    let ready = |model: &&Value| model["kind"] == "image" && model["state"] == "ready";
    listed
        .iter()
        .find(ready)
        .map(|model| text(&model["base_url"]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_tells_what_a_model_would_stop() {
        let model = |id: &str, kind: &str, state: &str, port: u16| json!({ "id": id, "name": id.to_uppercase(), "kind": kind, "state": state, "base_url": format!("http://127.0.0.1:{port}/v1") });
        let listed = [
            model("voice", "tts", "ready", 8001),
            model("flux", "image", "ready", 8003),
            model("glimmer", "llm", "stopped", 8000),
            model("qwen", "llm", "ready", 8000),
            model("old", "llm", "stopped", 8000),
        ];
        let running = json!({
            "voice": { "pids": [1], "on_gpu": false },
            "flux": { "pids": [2], "on_gpu": true },
            "glimmer": { "pids": [], "on_gpu": false },
            "qwen": { "pids": [3], "on_gpu": false },
        });
        let served = served(&listed, &running);
        assert_eq!(served.len(), 3, "language models only");
        assert_eq!(served[0].known.stops, ["FLUX", "QWEN"]);
        assert!(!served[0].known.up && !served[0].ready);
        assert!(served[1].known.up && served[1].ready && served[1].known.stops.is_empty());
        assert_eq!(served[1].model.url, "http://127.0.0.1:8000/v1");
        assert_eq!(served[1].known.label, "QWEN");
    }

    #[test]
    fn pictures_are_made_by_the_image_model_that_runs() {
        let model = |kind: &str, state: &str| json!({ "kind": kind, "state": state, "base_url": "http://here/v1" });
        let (chat, off, on) = (
            model("llm", "ready"),
            model("image", "stopped"),
            model("image", "ready"),
        );
        assert_eq!(pictures(&[chat.clone(), off]), None);
        assert_eq!(pictures(&[chat, on]).as_deref(), Some("http://here/v1"));
    }
}
