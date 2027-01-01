//! The model behind an OpenAI-compatible server.

use std::sync::atomic::{AtomicBool, Ordering};

use llm_providers_connector::{ChatRequest, Completion, Delta, Endpoint, stream};

use serde_json::Value;

use crate::model::looping::Listener;
use crate::model::{Answer, Call, Ending, Failure, Model, Piece, Prompt, Tokens};
use crate::protocol::Served;

/// How servers say that a prompt is too long: llama.cpp, then vLLM and the like.
const TOO_LONG: [&str; 4] = [
    "exceed_context_size",
    "exceeds the available context",
    "maximum context length",
    "context_length_exceeded",
];
/// Refusals that may not last: too slow, too many requests.
const PASSING: [&str; 2] = ["LLM HTTP 408", "LLM HTTP 429"];

/// A model served on this machine.
#[derive(Debug)]
pub struct Local {
    /// Where.
    endpoint: Endpoint,
    /// Which.
    id: String,
    /// Added to each request.
    settings: Value,
}

impl Local {
    /// Reaches the model of a request.
    pub fn new(served: &Served) -> Self {
        Self {
            endpoint: Endpoint {
                base_url: served.url.clone(),
                api_key: None,
            },
            id: served.id.clone(),
            settings: served.settings.clone(),
        }
    }
}

impl Model for Local {
    fn answer(
        &self,
        prompt: &Prompt<'_>,
        hear: &mut dyn FnMut(Piece<'_>),
    ) -> Result<Answer, Failure> {
        let request = ChatRequest {
            model: &self.id,
            system_prompt: prompt.rules,
            messages: prompt.messages,
            tools: prompt.tools,
            max_tokens: prompt.room,
            reasoning_effort: None,
            extra: &self.settings,
        };
        let stop = AtomicBool::new(false);
        let (mut text, mut thinking) = (Listener::default(), Listener::default());
        let ended = stream(&self.endpoint, &request, &stop, &mut |delta| {
            match delta {
                Delta::Text(part) => {
                    hear(Piece::Text(&part));
                    text.hear(&part);
                }
                Delta::Thinking(part) => {
                    hear(Piece::Thought(&part));
                    thinking.hear(&part);
                }
                Delta::ToolPreparing { name, .. } => hear(Piece::Call(&name)),
            }
            if text.is_looping() || thinking.is_looping() {
                stop.store(true, Ordering::Relaxed);
            }
        });
        let is_looping = text.is_looping() || thinking.is_looping();
        let heard = |ending| Answer {
            text: text.into_text(),
            thinking: thinking.into_text(),
            ending,
            ..Answer::default()
        };
        if is_looping {
            return Ok(heard(Ending::Looping));
        }
        match ended {
            Ok(done) if !done.finish_reason.is_empty() => Ok(answer(done)),
            // The server left without a word of goodbye.
            Ok(_) => broken(
                heard(Ending::Broken),
                "the model server stopped in the middle",
            ),
            Err(why) => broken(heard(Ending::Broken), &why),
        }
    }
}

/// An answer that came to its end.
fn answer(done: Completion) -> Answer {
    Answer {
        text: done.content,
        thinking: done.thinking,
        calls: done
            .tool_calls
            .into_iter()
            .map(|call| Call {
                id: call.id,
                name: call.name,
                arguments: call.arguments,
            })
            .collect(),
        ending: if done.finish_reason == "length" {
            Ending::Cut
        } else {
            Ending::Whole
        },
        tokens: Tokens {
            read: done.prompt_tokens,
            written: done.completion_tokens,
            reused: Some(done.cached_tokens),
        },
    }
}

/// What is left of an answer that was lost: what was heard, when there is something, else why.
fn broken(heard: Answer, why: &str) -> Result<Answer, Failure> {
    if !heard.text.trim().is_empty() {
        return Ok(heard);
    }
    Err(if TOO_LONG.iter().any(|words| why.contains(words)) {
        Failure::Full
    } else if why.starts_with("LLM HTTP 4") && !PASSING.iter().any(|words| why.starts_with(words)) {
        Failure::Refused(why.into())
    } else {
        Failure::Unreachable(why.into())
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::model::testing::{event, server};

    fn ask(status: &str, body: &str) -> (Result<Answer, Failure>, Value) {
        ask_aloud(status, body, &mut |_| ())
    }

    fn ask_aloud(
        status: &str,
        body: &str,
        hear: &mut dyn FnMut(Piece<'_>),
    ) -> (Result<Answer, Failure>, Value) {
        let (served, asked) = server(status, body);
        let prompt = Prompt {
            rules: "rules",
            messages: &[json!({ "role": "user", "content": "hi" })],
            tools: &json!([]),
            room: 50,
        };
        let answer = Local::new(&served).answer(&prompt, hear);
        (answer, asked.join().unwrap())
    }

    #[test]
    fn an_answer_is_heard_while_it_is_written() {
        let call = json!({ "tool_calls": [{ "id": "a", "function": { "name": "read", "arguments": "{}" } }] });
        let body = event(&json!({ "reasoning_content": "hm" }), None)
            + &event(&json!({ "content": "one " }), None)
            + &event(&json!({ "content": "two" }), None)
            + &event(&call, Some("tool_calls"));
        let mut heard = Vec::new();
        let mut hear = |piece: Piece<'_>| heard.push(format!("{piece:?}"));
        ask_aloud("200 OK", &body, &mut hear).0.unwrap();
        let all = [
            r#"Thought("hm")"#,
            r#"Text("one ")"#,
            r#"Text("two")"#,
            r#"Call("read")"#,
        ];
        assert_eq!(heard, all);
    }

    #[test]
    fn an_answer_is_read_and_the_settings_are_sent() {
        let call = json!({ "tool_calls": [{ "id": "a", "function": { "name": "read", "arguments": "{}" } }] });
        let body = event(&json!({ "reasoning_content": "hm" }), None)
            + &event(&json!({ "content": "hello" }), None)
            + &event(&call, Some("tool_calls"));
        let (answer, asked) = ask("200 OK", &body);
        let answer = answer.unwrap();
        assert_eq!(
            (answer.text.as_str(), answer.thinking.as_str()),
            ("hello", "hm")
        );
        assert_eq!(
            (answer.calls[0].name.as_str(), answer.tokens.total()),
            ("read", 9)
        );
        assert_eq!(answer.ending, Ending::Whole);
        assert_eq!(asked["chat_template_kwargs"]["enable_thinking"], false);
        assert_eq!(
            (&asked["max_tokens"], &asked["model"]),
            (&json!(50), &json!("small"))
        );
    }

    #[test]
    fn how_an_answer_ended_is_known() {
        let said = json!({ "content": "one, " });
        let (cut, _) = ask("200 OK", &event(&said, Some("length")));
        assert_eq!(cut.unwrap().ending, Ending::Cut);
        let (broken, _) = ask("200 OK", &event(&said, None));
        let broken = broken.unwrap();
        assert_eq!(
            (broken.ending, broken.text.as_str()),
            (Ending::Broken, "one, ")
        );
        let (looping, _) = ask(
            "200 OK",
            &event(&json!({ "content": "again and " }), None).repeat(900),
        );
        let looping = looping.unwrap();
        assert_eq!(looping.ending, Ending::Looping);
        assert!(looping.text.len() < 1000);
    }

    #[test]
    fn what_can_be_tried_again_is_told_from_what_cannot() {
        let failure = |status: &str, body: &str| ask(status, body).0.unwrap_err();
        let full = r#"{"error":{"type":"exceed_context_size_error"}}"#;
        assert_eq!(failure("400 Bad Request", full), Failure::Full);
        assert!(matches!(
            failure("400 Bad Request", "{}"),
            Failure::Refused(_)
        ));
        assert!(matches!(
            failure("429 Too Many Requests", ""),
            Failure::Unreachable(_)
        ));
        assert!(matches!(
            failure("503 Loading", ""),
            Failure::Unreachable(_)
        ));
        assert!(matches!(failure("200 OK", ""), Failure::Unreachable(_)));
    }
}
