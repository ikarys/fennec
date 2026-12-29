//! The model server: whether it answers, which models it runs, how much they hold.

use serde::Serialize;
use serde_json::Value;

use crate::http_json::get;

/// Tokens the engine is told the model holds: it compacts the session before that.
pub const CONTEXT: u64 = 200_000;

/// The model the engine asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    /// Address of its API, like `http://127.0.0.1:8000/v1`.
    pub url: String,
    /// Its name there.
    pub id: String,
}

/// What answers at the model address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Status {
    /// The name asked for. A server with one model answers whatever the name.
    pub model: String,
    /// The names it says it runs.
    pub served: Vec<String>,
    /// How many tokens it holds, never above `CONTEXT`.
    pub context: u64,
    /// From this many tokens on, it starts to forget.
    pub tight: u64,
    /// Something answers.
    pub reachable: bool,
}

impl Model {
    /// Whether the server answers.
    pub fn reachable(&self) -> bool {
        get(&self.models_url()).is_some()
    }

    /// What the server says of itself.
    pub fn status(&self) -> Status {
        let answer = get(&self.models_url()).filter(Value::is_object);
        let listed = answer
            .iter()
            .filter_map(|answer| answer["data"].as_array())
            .flatten();
        let models: Vec<&Value> = listed.filter(|model| model.is_object()).collect();
        let mine = models
            .iter()
            .find(|model| model["id"] == self.id.as_str())
            .or(models.first());
        let window = mine
            .and_then(|model| model["max_model_len"].as_u64().filter(|window| *window > 0)) // vLLM and the like
            .or_else(|| get(&self.props_url())?["default_generation_settings"]["n_ctx"].as_u64()) // llama.cpp
            .filter(|window| answer.is_some() && *window > 0);
        let context = window.map_or(CONTEXT, |window| window.min(CONTEXT));
        Status {
            model: self.id.clone(),
            served: models
                .iter()
                .map(|model| model["id"].as_str().unwrap_or_default().to_owned())
                .collect(),
            context,
            tight: fennec_engine::turn::tight(context),
            reachable: answer.is_some(),
        }
    }

    /// Whether it can look at pictures. Taken for granted when its server does not tell.
    pub fn sees(&self) -> bool {
        get(&self.props_url())
            .and_then(|props| props["modalities"]["vision"].as_bool())
            .unwrap_or(true)
    }

    /// Where llama.cpp tells how it was started.
    pub fn props_url(&self) -> String {
        format!("{}/props", self.root())
    }

    /// Where llama.cpp writes the prompt of a request, without answering it.
    pub fn template_url(&self) -> String {
        format!("{}/apply-template", self.root())
    }

    /// The address of the server itself.
    fn root(&self) -> &str {
        let base = self.url.trim_end_matches('/');
        base.strip_suffix("/v1").unwrap_or(base)
    }

    /// Where the models are listed.
    fn models_url(&self) -> String {
        format!("{}/models", self.url.trim_end_matches('/'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread;
    use std::time::Duration;

    /// Starts a tiny HTTP server answering `/v1/models` and `/props` from the given JSON.
    fn serve(models_json: &str, props_json: Option<&str>, models_status: u16) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let models_json = models_json.to_owned();
        let props_json = props_json.map(str::to_owned);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    continue;
                };
                let Some(path) = read_request(&mut stream) else {
                    continue;
                };
                let (status, body) = if path == "/v1/models" {
                    (models_status, models_json.clone())
                } else if path == "/props" {
                    match &props_json {
                        Some(body) => (200, body.clone()),
                        None => (404, "{}".to_owned()),
                    }
                } else {
                    (404, "{}".to_owned())
                };
                respond(&mut stream, status, &body);
            }
        });
        format!("http://127.0.0.1:{port}/v1")
    }

    /// Reads one request and returns its path.
    fn read_request(stream: &mut TcpStream) -> Option<String> {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let mut buf = Vec::new();
        let mut chunk = [0u8; 1024];
        loop {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    if buf.windows(4).any(|part| part == b"\r\n\r\n") {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let text = String::from_utf8_lossy(&buf);
        let first = text.lines().next()?;
        first.split_whitespace().nth(1).map(str::to_owned)
    }

    /// Writes a JSON HTTP response and closes.
    fn respond(stream: &mut TcpStream, status: u16, body: &str) {
        let reason = match status {
            200 => "OK",
            404 => "Not Found",
            _ => "OK",
        };
        let response = format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.flush();
    }

    /// Returns a port with nothing listening on it.
    fn unused_port() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        port
    }

    /// A server answering `/models` is reachable.
    #[test]
    fn reachable_true_when_models_answers() {
        let url = serve(r#"{"data":[]}"#, None, 200);
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        assert!(model.reachable());
    }

    /// Nothing listening is not reachable.
    #[test]
    fn reachable_false_when_nothing_listening() {
        let model = Model {
            url: format!("http://127.0.0.1:{}/v1", unused_port()),
            id: "asked".to_owned(),
        };
        assert!(!model.reachable());
    }

    /// A 404 from `/models` is not reachable.
    #[test]
    fn reachable_false_on_404() {
        let url = serve(r#"{"data":[]}"#, None, 404);
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        assert!(!model.reachable());
    }

    /// One model under another name gives its window and served name.
    #[test]
    fn one_model_under_another_name_uses_its_window_and_served_name() {
        let url = serve(
            r#"{"data":[{"id":"served-name","max_model_len":65536}]}"#,
            None,
            200,
        );
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        let status = model.status();
        assert_eq!(status.model, "asked");
        assert_eq!(status.served, vec!["served-name".to_owned()]);
        assert_eq!(status.context, 65_536);
        assert!(status.reachable);
    }

    /// The asked model wins over the first for `max_model_len`.
    #[test]
    fn asked_model_wins_over_first() {
        let url = serve(
            r#"{"data":[{"id":"first","max_model_len":8192},{"id":"asked","max_model_len":32768}]}"#,
            None,
            200,
        );
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        let status = model.status();
        assert_eq!(status.served, vec!["first".to_owned(), "asked".to_owned()]);
        assert_eq!(status.context, 32_768);
    }

    /// The asked model without a window falls back to `/props`, not the first.
    #[test]
    fn asked_model_without_window_falls_back_to_props() {
        let url = serve(
            r#"{"data":[{"id":"first","max_model_len":8192},{"id":"asked"}]}"#,
            Some(r#"{"default_generation_settings":{"n_ctx":4096}}"#),
            200,
        );
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        assert_eq!(model.status().context, 4_096);
        assert_eq!(model.status().tight, 3_276);
    }

    /// llama.cpp `n_ctx` in `/props` is used when no `max_model_len` is told.
    #[test]
    fn props_n_ctx_used_when_no_max_model_len() {
        let url = serve(
            r#"{"data":[{"id":"asked"}]}"#,
            Some(r#"{"default_generation_settings":{"n_ctx":16384}}"#),
            200,
        );
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        let status = model.status();
        assert_eq!(status.context, 16_384);
        assert_eq!(status.served, vec!["asked".to_owned()]);
        assert!(status.reachable);
    }

    /// A window from `max_model_len` never exceeds `CONTEXT`.
    #[test]
    fn never_above_context_from_max_model_len() {
        let url = serve(
            r#"{"data":[{"id":"asked","max_model_len":999999}]}"#,
            None,
            200,
        );
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        assert_eq!(model.status().context, CONTEXT);
    }

    /// A window from `/props` never exceeds `CONTEXT`.
    #[test]
    fn never_above_context_from_props() {
        let url = serve(
            r#"{"data":[{"id":"asked"}]}"#,
            Some(r#"{"default_generation_settings":{"n_ctx":999999}}"#),
            200,
        );
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        assert_eq!(model.status().context, CONTEXT);
    }

    /// Nothing told keeps `CONTEXT`.
    #[test]
    fn context_when_nothing_is_told() {
        let url = serve(r#"{"data":[{"id":"asked"}]}"#, Some("{}"), 200);
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        let status = model.status();
        assert_eq!(status.context, CONTEXT);
        assert!(status.reachable);
        assert_eq!(status.served, vec!["asked".to_owned()]);
    }

    /// A missing `/props` keeps `CONTEXT`.
    #[test]
    fn context_when_props_missing() {
        let url = serve(r#"{"data":[{"id":"asked"}]}"#, None, 200);
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        assert_eq!(model.status().context, CONTEXT);
    }

    /// Empty `data` is reachable with no served ids and `CONTEXT`.
    #[test]
    fn empty_data_keeps_context_and_reachable() {
        let url = serve(r#"{"data":[]}"#, None, 200);
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        let status = model.status();
        assert!(status.reachable);
        assert!(status.served.is_empty());
        assert_eq!(status.context, CONTEXT);
    }

    /// Missing `data` is still reachable and uses `/props`.
    #[test]
    fn missing_data_still_reachable_and_uses_props() {
        let url = serve(
            "{}",
            Some(r#"{"default_generation_settings":{"n_ctx":8192}}"#),
            200,
        );
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        let status = model.status();
        assert!(status.reachable);
        assert!(status.served.is_empty());
        assert_eq!(status.context, 8_192);
    }

    /// A non-object `/models` body is unreachable.
    #[test]
    fn non_object_models_is_unreachable() {
        let url = serve("[]", None, 200);
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        let status = model.status();
        assert!(!status.reachable);
        assert!(status.served.is_empty());
        assert_eq!(status.context, CONTEXT);
    }

    /// Nothing listening gives unreachable, empty served, and `CONTEXT`.
    #[test]
    fn nothing_listening_status() {
        let model = Model {
            url: format!("http://127.0.0.1:{}/v1", unused_port()),
            id: "asked".to_owned(),
        };
        let status = model.status();
        assert_eq!(status.model, "asked");
        assert!(!status.reachable);
        assert!(status.served.is_empty());
        assert_eq!(status.context, CONTEXT);
    }

    /// A zero `max_model_len` falls back to `/props`.
    #[test]
    fn zero_max_model_len_falls_back_to_props() {
        let url = serve(
            r#"{"data":[{"id":"asked","max_model_len":0}]}"#,
            Some(r#"{"default_generation_settings":{"n_ctx":12288}}"#),
            200,
        );
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        assert_eq!(model.status().context, 12_288);
    }

    /// Non-dict entries are ignored and non-string ids become empty.
    #[test]
    fn non_dict_entries_and_non_string_ids() {
        let url = serve(
            r#"{"data":["junk",{"id":123},{"id":"real","max_model_len":4096}]}"#,
            None,
            200,
        );
        let model = Model {
            url,
            id: "real".to_owned(),
        };
        let status = model.status();
        assert_eq!(status.served, vec![String::new(), "real".to_owned()]);
        assert_eq!(status.context, 4_096);
    }

    /// Malformed `/models` JSON is unreachable.
    #[test]
    fn malformed_models_json_is_unreachable() {
        let url = serve("not json", None, 200);
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        let status = model.status();
        assert!(!status.reachable);
        assert!(status.served.is_empty());
        assert_eq!(status.context, CONTEXT);
    }

    /// A float window is not an integer window.
    #[test]
    fn float_window_ignored() {
        let url = serve(
            r#"{"data":[{"id":"asked","max_model_len":65536.0}]}"#,
            None,
            200,
        );
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        assert_eq!(model.status().context, CONTEXT);
    }

    /// A negative window is ignored.
    #[test]
    fn negative_window_ignored() {
        let url = serve(r#"{"data":[{"id":"asked","max_model_len":-5}]}"#, None, 200);
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        assert_eq!(model.status().context, CONTEXT);
    }

    /// Only a server that says it is blind is.
    #[test]
    fn sees_unless_told_otherwise() {
        let sees = |props| {
            let model = Model {
                url: serve("{}", props, 200),
                id: "asked".to_owned(),
            };
            model.sees()
        };
        assert!(sees(None) && sees(Some("{}")));
        assert!(sees(Some(r#"{"modalities":{"vision":true}}"#)));
        assert!(!sees(Some(r#"{"modalities":{"vision":false}}"#)));
    }

    /// `props_url` strips `/v1` and trailing slashes.
    #[test]
    fn props_url_strips_v1_and_trailing_slashes() {
        for url in [
            "http://127.0.0.1:8000/v1",
            "http://127.0.0.1:8000/v1/",
            "http://127.0.0.1:8000/v1///",
        ] {
            let model = Model {
                url: url.to_owned(),
                id: "x".to_owned(),
            };
            assert_eq!(model.props_url(), "http://127.0.0.1:8000/props");
        }
    }

    /// `props_url` works without `/v1`.
    #[test]
    fn props_url_without_v1() {
        for url in ["http://127.0.0.1:8000", "http://127.0.0.1:8000/"] {
            let model = Model {
                url: url.to_owned(),
                id: "x".to_owned(),
            };
            assert_eq!(model.props_url(), "http://127.0.0.1:8000/props");
        }
    }

    /// Status serializes with the expected fields.
    #[test]
    fn status_serializes_with_expected_fields() {
        let url = serve(
            r#"{"data":[{"id":"served-name","max_model_len":65536}]}"#,
            None,
            200,
        );
        let model = Model {
            url,
            id: "asked".to_owned(),
        };
        let value = serde_json::to_value(model.status()).unwrap();
        assert_eq!(value["model"], "asked");
        assert_eq!(value["served"], serde_json::json!(["served-name"]));
        assert_eq!(value["context"], 65_536);
        assert_eq!(value["reachable"], true);
    }
}
