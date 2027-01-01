//! The model server: whether it answers, which models it runs, how much they hold.

use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use fennec_core::context::Room;
use fennec_core::view::models::Trouble;

use crate::http_json::Caller;
use crate::models::api_key::ApiKey;
use crate::models::listed;

/// The most tokens the engine counts on, and what it tries when the server does not say how many the model holds: it
/// sums the conversation up before that, or once the server refuses it.
pub const CONTEXT: u64 = 200_000;

/// Longest wait for a model to be loaded.
const LOADING: Duration = Duration::from_secs(1800);

/// What runs the turns of a model.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Runner {
    /// Our engine, which asks a server for it.
    #[default]
    Own,
    /// Claude Code, which has its own models.
    Claude,
    /// Codex, which has its own too.
    Codex,
}

/// The model the engine asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Model {
    /// Address of its API, like `http://127.0.0.1:8000/v1`.
    pub url: String,
    /// Its name there.
    pub id: String,
    /// What opens its server.
    pub key: ApiKey,
    /// Its server is on the Internet.
    pub away: bool,
    /// Where the agent reaches it instead, when it has a key: the agent never gets that. "" otherwise.
    pub relay: String,
    /// How many tokens it holds, as the user or its server says.
    pub holds: Option<u64>,
    /// It can look at pictures. `None` when its list does not tell.
    pub sees: Option<bool>,
    /// Its server is llama-swap, which starts the one of each model and only passes the addresses of OpenAI on.
    pub swapped: bool,
    /// What runs its turns.
    pub runner: Runner,
}

/// How many tokens a model holds, as its line in the list of its server says. `None` when it does not.
pub fn window(line: &Value) -> Option<u64> {
    let told = ["max_model_len", "context_length"].map(|name| line[name].as_u64());
    told.into_iter().flatten().find(|window| *window > 0)
}

/// Whether a model can look at pictures, as its line in the list of its server says. `None` when it does not.
pub fn sees(line: &Value) -> Option<bool> {
    let takes = line["architecture"]["input_modalities"].as_array();
    let takes = takes.filter(|takes| !takes.is_empty())?;
    Some(takes.iter().any(|one| one == "image"))
}

/// What answers at the model address.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Status {
    /// The name asked for. A server with one model answers whatever the name.
    pub model: String,
    /// The names it says it runs.
    pub served: Vec<String>,
    /// How many tokens it holds, never above `CONTEXT`. `None` when its server does not say.
    pub context: Option<u64>,
    /// From this many tokens on, it starts to forget.
    pub tight: Option<u64>,
    /// Something answers.
    pub reachable: bool,
}

impl Status {
    /// How much it holds, when that is known.
    pub fn room(&self) -> Option<Room> {
        let (holds, tight) = (self.context?, self.tight?);
        Some(Room { holds, tight })
    }

    /// The same, for a model that holds this many tokens.
    pub fn holding(self, context: Option<u64>) -> Self {
        let context = context.map(|window| window.min(CONTEXT));
        Self {
            context,
            tight: context.map(fennec_engine::turn::tight),
            ..self
        }
    }
}

impl Model {
    /// How its server is spoken to.
    pub fn caller(&self) -> Caller<'_> {
        Caller {
            key: self.key.text(),
            away: self.away,
        }
    }

    /// Whether it is the same one, whatever is known of it.
    pub fn is(&self, other: &Self) -> bool {
        (&self.url, &self.id) == (&other.url, &other.id)
    }

    /// Where the agent reaches it.
    pub fn door(&self) -> &str {
        if self.relay.is_empty() {
            &self.url
        } else {
            &self.relay
        }
    }

    /// It is the user's, but not for what they build: it has a key, or it is not at home.
    pub fn is_lent(&self) -> bool {
        self.away || !self.relay.is_empty()
    }

    /// Whether the server answers. One that only lets the owner of a key in does, when it says no: waiting changes nothing.
    pub fn reachable(&self) -> bool {
        if self.runner != Runner::Own {
            return true;
        }
        match listed::list(self.caller(), &self.url) {
            Ok(_) => true,
            Err(Trouble::Silent) => false,
            Err(Trouble::Shut | Trouble::NoList) => self.away || !self.key.is_empty(),
        }
    }

    /// What the server says of itself. One of the Internet is not asked again: its list says it all.
    pub fn status(&self) -> Status {
        if self.away {
            let status = Status {
                model: self.id.clone(),
                served: vec![self.id.clone()],
                reachable: true,
                ..Status::default()
            };
            if self.runner != Runner::Own {
                // It sums its conversations up by itself: our own limit is not its.
                return Status {
                    context: self.holds,
                    tight: self.holds.map(fennec_engine::turn::tight),
                    ..status
                };
            }
            return status.holding(self.holds);
        }
        let answer = self.list();
        let listed = answer
            .iter()
            .filter_map(|answer| answer["data"].as_array())
            .flatten();
        let models: Vec<&Value> = listed.filter(|model| model.is_object()).collect();
        let mine = self.mine(&models);
        let holds = self
            .holds
            .or_else(|| mine.and_then(window))
            .or_else(|| self.props(mine)?["default_generation_settings"]["n_ctx"].as_u64())
            .filter(|window| answer.is_some() && *window > 0);
        Status {
            model: self.id.clone(),
            served: models
                .iter()
                .map(|model| model["id"].as_str().unwrap_or_default().to_owned())
                .collect(),
            reachable: answer.is_some(),
            ..Status::default()
        }
        .holding(holds)
    }

    /// Has it loaded: a request is what does it, on every server. `None` when nobody answers, else why it cannot be.
    pub fn load(&self) -> Option<Result<(), String>> {
        let hello = json!({
            "model": self.id,
            "messages": [{ "role": "user", "content": "hello" }],
            "max_tokens": 1,
        });
        let url = format!("{}/chat/completions", self.url.trim_end_matches('/'));
        let (status, answer) = self.caller().post(&url, &hello, Some(LOADING))?;
        if (200..300).contains(&status) {
            return Some(Ok(()));
        }
        let error = &answer["error"];
        let why = error["message"].as_str().or(error.as_str());
        Some(Err(why.map_or_else(
            || format!("its server answers HTTP {status}"),
            Into::into,
        )))
    }

    /// Its line in the list of its server. A server with one model answers whatever the name.
    fn mine<'a>(&self, models: &[&'a Value]) -> Option<&'a Value> {
        let named = models.iter().find(|model| model["id"] == self.id.as_str());
        named.or(models.first()).copied()
    }

    /// How llama.cpp was started. Not asked of a model that is not loaded: some servers would load it for that.
    fn props(&self, mine: Option<&Value>) -> Option<Value> {
        let state = mine.and_then(|model| model["status"]["value"].as_str());
        let asked = [("model", self.id.as_str()), ("autoload", "false")];
        state
            .is_none_or(|state| state == "loaded")
            .then(|| self.caller().get(&self.props_url(), &asked))?
    }

    /// Whether it can look at pictures. Taken for granted when its server does not tell.
    pub fn sees(&self) -> bool {
        if let Some(sees) = self.sees.or(self.away.then_some(true)) {
            return sees;
        }
        let answer = self.list().unwrap_or_default();
        let models: Vec<&Value> = answer["data"].as_array().into_iter().flatten().collect();
        let mine = self.mine(&models);
        let told = mine.and_then(sees).or_else(|| {
            let props = self.props(mine)?;
            props["modalities"]["vision"].as_bool()
        });
        told.unwrap_or(true)
    }

    /// The list of its server.
    fn list(&self) -> Option<Value> {
        let answer = listed::list(self.caller(), &self.url).ok();
        answer.filter(Value::is_object)
    }

    /// Where llama.cpp tells how it was started.
    pub fn props_url(&self) -> String {
        format!("{}/props", self.root())
    }

    /// Where llama.cpp writes the prompt of a request, without answering it.
    pub fn template_url(&self) -> String {
        format!("{}/apply-template", self.root())
    }

    /// The address of the server itself. Behind llama-swap, asking there loads the model: only for one that is.
    fn root(&self) -> String {
        let base = self.url.trim_end_matches('/');
        let base = base.strip_suffix("/v1").unwrap_or(base);
        if self.swapped {
            format!("{base}/upstream/{}", self.id)
        } else {
            base.to_owned()
        }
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
        let path = first.split_whitespace().nth(1)?.split('?').next()?;
        Some(path.to_owned())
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
            ..Model::default()
        };
        assert!(model.reachable());
    }

    /// A server that says no to a key answers all the same.
    #[test]
    fn a_server_that_refuses_a_key_is_reachable() {
        let mut model = Model {
            url: serve("{}", None, 401),
            ..Model::default()
        };
        assert!(!model.reachable());
        model.key = ApiKey::typed("hush");
        assert!(model.reachable());
    }

    /// A model of the Internet tells what its list said, without being asked again.
    #[test]
    fn a_model_of_the_internet_is_not_asked_again() {
        let model = Model {
            url: format!("http://127.0.0.1:{}/v1", unused_port()),
            id: "far".to_owned(),
            away: true,
            holds: Some(64_000),
            ..Model::default()
        };
        let status = model.status();
        assert_eq!((status.context, status.reachable), (Some(64_000), true));
        assert!(model.sees());
    }

    /// Nothing listening is not reachable.
    #[test]
    fn reachable_false_when_nothing_listening() {
        let model = Model {
            url: format!("http://127.0.0.1:{}/v1", unused_port()),
            id: "asked".to_owned(),
            ..Model::default()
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
            ..Model::default()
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
            ..Model::default()
        };
        let status = model.status();
        assert_eq!(status.model, "asked");
        assert_eq!(status.served, vec!["served-name".to_owned()]);
        assert_eq!(status.context, Some(65_536));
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
            ..Model::default()
        };
        let status = model.status();
        assert_eq!(status.served, vec!["first".to_owned(), "asked".to_owned()]);
        assert_eq!(status.context, Some(32_768));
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
            ..Model::default()
        };
        assert_eq!(model.status().context, Some(4_096));
        assert_eq!(model.status().tight, Some(3_276));
    }

    /// Some servers call it `context_length`.
    #[test]
    fn context_length_is_read_too() {
        let url = serve(
            r#"{"data":[{"id":"asked","max_model_len":null,"context_length":32000}]}"#,
            None,
            200,
        );
        let model = Model {
            url,
            id: "asked".to_owned(),
            ..Model::default()
        };
        assert_eq!(model.status().context, Some(32_000));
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
            ..Model::default()
        };
        let status = model.status();
        assert_eq!(status.context, Some(16_384));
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
            ..Model::default()
        };
        assert_eq!(model.status().context, Some(CONTEXT));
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
            ..Model::default()
        };
        assert_eq!(model.status().context, Some(CONTEXT));
    }

    /// Nothing told is not made up.
    #[test]
    fn a_window_nobody_tells_is_not_known() {
        let url = serve(r#"{"data":[{"id":"asked"}]}"#, Some("{}"), 200);
        let model = Model {
            url,
            id: "asked".to_owned(),
            ..Model::default()
        };
        let status = model.status();
        assert_eq!(status.context, None);
        assert!(status.reachable);
        assert_eq!(status.served, vec!["asked".to_owned()]);
    }

    /// A missing `/props` is not made up.
    #[test]
    fn a_window_is_not_known_without_props() {
        let url = serve(r#"{"data":[{"id":"asked"}]}"#, None, 200);
        let model = Model {
            url,
            id: "asked".to_owned(),
            ..Model::default()
        };
        assert_eq!(model.status().context, None);
    }

    /// Empty `data` is reachable with no served ids.
    #[test]
    fn empty_data_is_reachable() {
        let url = serve(r#"{"data":[]}"#, None, 200);
        let model = Model {
            url,
            id: "asked".to_owned(),
            ..Model::default()
        };
        let status = model.status();
        assert!(status.reachable);
        assert!(status.served.is_empty());
        assert_eq!(status.context, None);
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
            ..Model::default()
        };
        let status = model.status();
        assert!(status.reachable);
        assert!(status.served.is_empty());
        assert_eq!(status.context, Some(8_192));
    }

    /// A non-object `/models` body is unreachable.
    #[test]
    fn non_object_models_is_unreachable() {
        let url = serve("[]", None, 200);
        let model = Model {
            url,
            id: "asked".to_owned(),
            ..Model::default()
        };
        let status = model.status();
        assert!(!status.reachable);
        assert!(status.served.is_empty());
        assert_eq!(status.context, None);
    }

    /// Nothing listening gives unreachable and empty served.
    #[test]
    fn nothing_listening_status() {
        let model = Model {
            url: format!("http://127.0.0.1:{}/v1", unused_port()),
            id: "asked".to_owned(),
            ..Model::default()
        };
        let status = model.status();
        assert_eq!(status.model, "asked");
        assert!(!status.reachable);
        assert!(status.served.is_empty());
        assert_eq!(status.context, None);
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
            ..Model::default()
        };
        assert_eq!(model.status().context, Some(12_288));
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
            ..Model::default()
        };
        let status = model.status();
        assert_eq!(status.served, vec![String::new(), "real".to_owned()]);
        assert_eq!(status.context, Some(4_096));
    }

    /// Malformed `/models` JSON is unreachable.
    #[test]
    fn malformed_models_json_is_unreachable() {
        let url = serve("not json", None, 200);
        let model = Model {
            url,
            id: "asked".to_owned(),
            ..Model::default()
        };
        let status = model.status();
        assert!(!status.reachable);
        assert!(status.served.is_empty());
        assert_eq!(status.context, None);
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
            ..Model::default()
        };
        assert_eq!(model.status().context, None);
    }

    /// A negative window is ignored.
    #[test]
    fn negative_window_ignored() {
        let url = serve(r#"{"data":[{"id":"asked","max_model_len":-5}]}"#, None, 200);
        let model = Model {
            url,
            id: "asked".to_owned(),
            ..Model::default()
        };
        assert_eq!(model.status().context, None);
    }

    /// Only a server that says it is blind is.
    #[test]
    fn sees_unless_told_otherwise() {
        let sees = |props| {
            let model = Model {
                url: serve("{}", props, 200),
                id: "asked".to_owned(),
                ..Model::default()
            };
            model.sees()
        };
        assert!(sees(None) && sees(Some("{}")));
        assert!(sees(Some(r#"{"modalities":{"vision":true}}"#)));
        assert!(!sees(Some(r#"{"modalities":{"vision":false}}"#)));
    }

    /// The list of the server comes first.
    #[test]
    fn what_the_list_says_of_pictures_is_believed() {
        let sees = |takes: &str| {
            let list = format!(
                r#"{{"data":[{{"id":"asked","architecture":{{"input_modalities":{takes}}}}}]}}"#
            );
            let model = Model {
                url: serve(&list, Some(r#"{"modalities":{"vision":false}}"#), 200),
                id: "asked".to_owned(),
                ..Model::default()
            };
            model.sees()
        };
        assert!(sees(r#"["text","image"]"#));
        assert!(!sees(r#"["text"]"#) && !sees("[]"));
    }

    /// Looking at a model never loads it.
    #[test]
    fn a_model_that_is_not_loaded_is_not_disturbed() {
        let status = |state: &str| {
            let list = format!(r#"{{"data":[{{"id":"asked","status":{{"value":"{state}"}}}}]}}"#);
            let props = r#"{"default_generation_settings":{"n_ctx":4096}}"#;
            let model = Model {
                url: serve(&list, Some(props), 200),
                id: "asked".to_owned(),
                ..Model::default()
            };
            model.status().context
        };
        assert_eq!((status("unloaded"), status("loaded")), (None, Some(4096)));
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
                ..Model::default()
            };
            assert_eq!(model.props_url(), "http://127.0.0.1:8000/props");
        }
    }

    /// Behind llama-swap, the server of the model has an address of its own.
    #[test]
    fn the_server_of_a_swapped_model_is_behind_another() {
        let model = Model {
            url: "http://127.0.0.1:9292/v1".to_owned(),
            id: "glimmer".to_owned(),
            swapped: true,
            ..Model::default()
        };
        let behind = "http://127.0.0.1:9292/upstream/glimmer";
        assert_eq!(model.props_url(), format!("{behind}/props"));
        assert_eq!(model.template_url(), format!("{behind}/apply-template"));
    }

    /// `props_url` works without `/v1`.
    #[test]
    fn props_url_without_v1() {
        for url in ["http://127.0.0.1:8000", "http://127.0.0.1:8000/"] {
            let model = Model {
                url: url.to_owned(),
                id: "x".to_owned(),
                ..Model::default()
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
            ..Model::default()
        };
        let value = serde_json::to_value(model.status()).unwrap();
        assert_eq!(value["model"], "asked");
        assert_eq!(value["served"], serde_json::json!(["served-name"]));
        assert_eq!(value["context"], 65_536);
        assert_eq!(value["reachable"], true);
    }
}
