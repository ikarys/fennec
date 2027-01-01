//! How long a model can think. Its own template tells: it is asked to write a prompt, which generates nothing.

use fennec_core::mind::Efforts;
use serde_json::{Value, json};

use crate::engine::model::Model;

/// The efforts models have, the shortest first.
const LEVELS: [&str; 5] = [OFF, "low", "medium", "high", "xhigh"];
/// Every name servers give them, the shortest first.
const ORDER: [&str; 7] = [OFF, "minimal", "low", "medium", "high", "xhigh", "max"];
/// It does not think.
const OFF: &str = "off";

/// What is added to a request for an effort. Nothing for "": the model does as usual.
pub fn asked(effort: &str) -> Value {
    match effort {
        "" => json!({}),
        // The one name templates agree on for this.
        OFF => json!({ "enable_thinking": false }),
        effort => json!({ "reasoning_effort": effort }),
    }
}

/// The same, as it is put in a request to the server of a model. `away`: on the Internet, where templates are not shown
/// and what is not known is refused.
pub fn in_request(effort: &str, away: bool) -> Value {
    match effort {
        "" => json!({}),
        OFF if away => json!({ "reasoning_effort": "none" }),
        effort if away => json!({ "reasoning_effort": effort }),
        effort => json!({ "chat_template_kwargs": asked(effort) }),
    }
}

/// Reads what a server tells of them in its list. Empty when it does not.
pub fn told(reasoning: &Value) -> Efforts {
    let ours = |name: &str| if name == "none" { OFF } else { name }.to_owned();
    let levels = reasoning["supported_efforts"].as_array();
    let levels = levels.into_iter().flatten().filter_map(Value::as_str);
    let mut levels: Vec<String> = levels.map(ours).collect();
    levels.sort_by_key(|level| {
        ORDER
            .iter()
            .position(|one| one == level)
            .unwrap_or(ORDER.len())
    });
    Efforts {
        usual: reasoning["default_effort"]
            .as_str()
            .map_or_else(String::new, ours),
        levels,
    }
}

/// Asks a loaded model. `None` when it does not answer; no level when its server cannot tell.
pub fn read(model: &Model) -> Option<Efforts> {
    let url = model.template_url();
    let prompt = |effort: &str| {
        let body = json!({
            "model": model.id,
            "messages": [{ "role": "user", "content": "hello" }],
            "chat_template_kwargs": asked(effort),
        });
        let (_, answer) = model.caller().post(&url, &body, None)?;
        Some(answer["prompt"].as_str().map(str::to_owned))
    };
    let Some(plain) = prompt("")? else {
        return Some(Efforts::default());
    };
    Some(sort(
        Some(&plain),
        prompt("no such effort")?.as_deref(),
        |level| prompt(level).flatten(),
    ))
}

/// Keeps the levels that change the prompt. `plain` is the prompt without any effort, `wrong` the one with an effort
/// that does not exist: `None` when it is refused. An "off" that says the same as "low" does not stop it from thinking.
fn sort(
    plain: Option<&str>,
    wrong: Option<&str>,
    prompt: impl Fn(&str) -> Option<String>,
) -> Efforts {
    let mut efforts = Efforts::default();
    for level in LEVELS {
        let ignored = if level == OFF { plain } else { wrong };
        let Some(given) = prompt(level).filter(|given| Some(given.as_str()) != ignored) else {
            continue;
        };
        if level == OFF && prompt("low").as_ref() == Some(&given) {
            continue;
        }
        if Some(given.as_str()) == plain {
            efforts.usual = level.into();
        }
        efforts.levels.push(level.into());
    }
    efforts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A template that writes its effort, `usual` when none is given.
    fn strict(accepts: &'static [&str], usual: &str) -> Efforts {
        let prompt = |level: &str| accepts.contains(&level).then(|| level.to_owned());
        sort(Some(usual), None, prompt)
    }

    #[test]
    fn only_what_the_template_accepts_is_offered() {
        let qwen = strict(&["off", "low", "high", "xhigh"], "high");
        assert_eq!(qwen.levels, ["off", "low", "high", "xhigh"]);
        assert_eq!(qwen.usual, "high");
    }

    #[test]
    fn what_a_server_tells_is_put_in_order() {
        let told = |reasoning| told(&reasoning);
        let glimmer = told(
            json!({ "supported_efforts": ["xhigh", "low", "none"], "default_effort": "xhigh" }),
        );
        assert_eq!(glimmer.levels, ["off", "low", "xhigh"]);
        assert_eq!(glimmer.usual, "xhigh");
        assert_eq!(told(json!({ "mandatory": false })), Efforts::default());
        assert_eq!(told(Value::Null), Efforts::default());
    }

    #[test]
    fn a_server_of_the_internet_is_asked_in_its_own_words() {
        assert_eq!(in_request("", true), json!({}));
        assert_eq!(
            in_request("off", true),
            json!({ "reasoning_effort": "none" })
        );
        assert_eq!(
            in_request("low", true),
            json!({ "reasoning_effort": "low" })
        );
        let near = json!({ "chat_template_kwargs": { "enable_thinking": false } });
        assert_eq!(in_request("off", false), near);
    }

    #[test]
    fn a_setting_the_template_ignores_is_not_offered() {
        // It thinks as usual whatever "off" says.
        let prompt = |level: &str| Some(if level == "off" { "xhigh" } else { level }.to_owned());
        let glimmer = sort(Some("xhigh"), None, prompt);
        assert_eq!(glimmer.levels, ["low", "medium", "high", "xhigh"]);
        assert_eq!(glimmer.usual, "xhigh");
        // "off" is its shortest effort under another name.
        let prompt = |level: &str| Some(if level == "off" { "low" } else { level }.to_owned());
        assert_eq!(sort(Some("xhigh"), None, prompt), glimmer);
        let deaf = sort(Some("hi"), Some("hi"), |_| Some("hi".into()));
        assert_eq!(deaf, Efforts::default());
        // A server without that address.
        assert_eq!(sort(None, None, |_| None), Efforts::default());
    }
}
