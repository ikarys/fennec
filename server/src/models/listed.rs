//! What a server says of one of its models, in the list every OpenAI-compatible server gives. Only the name is sure to be
//! there: the rest is the form llama.cpp, llama-swap and OpenRouter share, and what is absent is never made up.

use fennec_core::mind::Known;
use fennec_core::view::models::Trouble;
use serde_json::Value;

use crate::engine::model::{self, Model};
use crate::http_json::Caller;
use crate::models::efforts;

/// Fewest tokens a model must hold to be talked to: the rules and the tools take half of that before the first word.
/// Servers list small models made for other work, like embeddings, as if they wrote text.
const SMALLEST: u64 = 8192;

/// A model a server gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Served {
    /// What the user reads of it.
    pub known: Known,
    /// How it is reached.
    pub model: Model,
    /// It can be talked to. Taken for granted when its server does not tell.
    pub talks: bool,
    /// It makes pictures.
    pub draws: bool,
}

/// Reads the list of the server at `url`.
pub fn list(caller: Caller<'_>, url: &str) -> Result<Value, Trouble> {
    let address = format!("{}/models", url.trim_end_matches('/'));
    caller.read(&address, &[]).map_err(|status| match status {
        Some(401 | 403) => Trouble::Shut,
        // It answers, but not that: a slip in the address, or a server without a list.
        Some(200..=299 | 404 | 405) => Trouble::NoList,
        _ => Trouble::Silent,
    })
}

/// Reads one line of the list of the server at `url`. `None` for a model that cannot be asked anything.
pub fn read(url: &str, line: &Value) -> Option<Served> {
    let id = line["id"].as_str().filter(|id| !id.is_empty())?;
    let state = line["status"]["value"].as_str();
    if matches!(state, Some("downloading" | "incomplete")) {
        return None;
    }
    let gives = line["architecture"]["output_modalities"].as_array();
    let gives = gives.filter(|gives| !gives.is_empty());
    let makes = |what: &str| gives.map(|gives| gives.iter().any(|one| one == what));
    // A name llama-swap gives to one of its other models: it is in the list already, and nothing is told of this one.
    let swap = &line["meta"]["llamaswap"];
    let shortcut = swap["type"] == "profile";
    let name = line["name"].as_str().filter(|name| !name.is_empty());
    Some(Served {
        known: Known {
            id: id.into(),
            label: name.unwrap_or(id).into(),
            efforts: efforts::told(&line["reasoning"]),
            // A server that says nothing of it does what it has to when the model is asked.
            up: state.is_none_or(|state| state == "loaded"),
            ..Known::default()
        },
        model: Model {
            url: url.into(),
            id: id.into(),
            holds: model::window(line),
            sees: model::sees(line),
            // One that does not say what is loaded is not asked more: that would load it.
            swapped: swap.is_object() && state.is_some(),
            ..Model::default()
        },
        talks: !shortcut
            && makes("text").unwrap_or(true)
            && model::window(line).is_none_or(|window| window >= SMALLEST),
        draws: makes("image").unwrap_or(false),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn of(line: &Value) -> Served {
        read("http://here/v1", line).unwrap()
    }

    #[test]
    fn a_server_that_says_everything_is_believed() {
        let glimmer = of(&json!({
            "id": "glimmer", "name": "Glimmer", "status": { "value": "unloaded" },
            "architecture": { "input_modalities": ["text", "image"], "output_modalities": ["text"] },
            "reasoning": { "supported_efforts": ["high", "low"], "default_effort": "high" },
        }));
        assert_eq!(glimmer.known.label, "Glimmer");
        assert!(!glimmer.known.up && glimmer.talks && !glimmer.draws);
        assert_eq!(glimmer.known.efforts.levels, ["low", "high"]);
        let flux = of(&json!({
            "id": "flux", "status": { "value": "loaded" },
            "architecture": { "output_modalities": ["image"] },
        }));
        assert!(flux.known.up && !flux.talks && flux.draws);
    }

    #[test]
    fn a_model_too_small_to_work_is_not_talked_to() {
        let talks = |window: u64| {
            of(&json!({
                "id": "one", "context_length": window, "architecture": { "output_modalities": ["text"] },
            }))
            .talks
        };
        assert!(!talks(2048) && talks(8192));
        assert!(talks(0), "it was not told");
    }

    #[test]
    fn a_shortcut_to_another_model_is_not_offered() {
        let line = |kind: &str| json!({ "id": "llm", "meta": { "llamaswap": { "type": kind } } });
        assert!(!of(&line("profile")).talks);
        assert!(of(&line("model")).talks);
    }

    #[test]
    fn a_name_alone_is_enough() {
        let one = of(&json!({ "id": "llama3:8b", "object": "model", "owned_by": "library" }));
        assert_eq!(
            (one.known.id.as_str(), one.known.label.as_str()),
            ("llama3:8b", "llama3:8b")
        );
        assert!(one.known.up && one.talks && !one.draws);
        assert!(one.known.efforts.levels.is_empty());
    }

    #[test]
    fn what_cannot_be_asked_is_left_out() {
        for line in [
            json!("junk"),
            json!({ "id": 3 }),
            json!({ "id": "" }),
            json!({ "id": "half", "status": { "value": "downloading" } }),
            json!({ "id": "half", "status": { "value": "incomplete" } }),
        ] {
            assert_eq!(read("", &line), None, "{line}");
        }
    }
}
