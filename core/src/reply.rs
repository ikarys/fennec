//! Reads the JSON object a model puts in its reply, tolerating what models do around it.

use serde_json::{Map, Value};

/// What a model answers instead of starting big work: it wants to be asked for a plan.
pub const HANDOFF: &str = "[[HANDOFF]]";

/// Why a reply cannot be used. The text is sent back to the model for its next attempt.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReplyError {
    /// Nothing in the reply looks like an object.
    #[error("no JSON object in reply")]
    Missing,
    /// There is one, but it cannot be read.
    #[error("{0}")]
    Invalid(String),
}

/// The last ```json block of a reply, else what stands between its outermost braces.
pub fn object(text: &str) -> Result<Map<String, Value>, ReplyError> {
    let found = last_block(text)
        .or_else(|| {
            let (start, end) = (text.find('{')?, text.rfind('}')?);
            (end > start).then(|| &text[start..=end])
        })
        .ok_or(ReplyError::Missing)?;
    match serde_json::from_str(&escape_controls(found)) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err(ReplyError::Invalid("the reply is not an object".into())),
        Err(error) => Err(ReplyError::Invalid(error.to_string())),
    }
}

/// Content of the last closed ```json block.
fn last_block(text: &str) -> Option<&str> {
    let mut rest = text;
    let mut found = None;
    while let Some(at) = rest.find("```json") {
        let body = &rest[at + 7..];
        let Some(end) = body.find("```") else { break };
        found = Some(body[..end].trim());
        rest = &body[end + 3..];
    }
    found
}

/// Escapes the raw line breaks and tabs that models leave inside strings, which JSON forbids.
fn escape_controls(json: &str) -> String {
    let (mut out, mut inside, mut escaped) = (String::with_capacity(json.len()), false, false);
    for c in json.chars() {
        if inside && c.is_control() {
            out.push_str(&format!("\\u{:04x}", u32::from(c)));
            escaped = false;
            continue;
        }
        if c == '"' && !escaped {
            inside = !inside;
        }
        escaped = inside && c == '\\' && !escaped;
        out.push(c);
    }
    out
}

/// The text under `key`, empty when it is missing or not a text.
pub fn text(map: &Map<String, Value>, key: &str) -> String {
    map.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The texts of the list under `key`, leaving out what is not a text.
pub fn texts(map: &Map<String, Value>, key: &str) -> Vec<String> {
    items(map, key)
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// The objects of the list under `key`, leaving out what is not an object.
pub fn objects<'a>(
    map: &'a Map<String, Value>,
    key: &str,
) -> impl Iterator<Item = &'a Map<String, Value>> {
    items(map, key).iter().filter_map(Value::as_object)
}

/// The list under `key`, empty when it is missing or not a list.
fn items<'a>(map: &'a Map<String, Value>, key: &str) -> &'a [Value] {
    map.get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_block_wins_over_the_braces_around_it() {
        let reply = "{no} ```json\n{\"a\": 1}\n``` then ```json {\"a\": 2} ``` {end}";
        assert_eq!(object(reply).unwrap()["a"], 2);
        assert_eq!(
            object("so: {\"a\": {\"b\": 3}} there").unwrap()["a"]["b"],
            3
        );
    }

    #[test]
    fn raw_line_breaks_inside_a_string_are_read() {
        let map = object("{\"a\": \"one\ntwo\\\"\tx\",\n \"b\": 1}").unwrap();
        assert_eq!(text(&map, "a"), "one\ntwo\"\tx");
    }

    #[test]
    fn what_is_not_an_object_is_refused() {
        assert_eq!(object("hello"), Err(ReplyError::Missing));
        assert_eq!(object("} {"), Err(ReplyError::Missing));
        assert!(matches!(object("{nope}"), Err(ReplyError::Invalid(_))));
        assert!(matches!(
            object("```json [1] ```"),
            Err(ReplyError::Invalid(_))
        ));
    }

    #[test]
    fn wrong_types_read_as_nothing() {
        let map = object(r#"{"a": 1, "b": ["x", 2, null], "c": "x", "d": [{"e": 1}, 3]}"#).unwrap();
        assert_eq!(text(&map, "a"), "");
        assert_eq!(texts(&map, "b"), ["x"]);
        assert!(texts(&map, "c").is_empty() && texts(&map, "zz").is_empty());
        assert_eq!(objects(&map, "d").count(), 1);
    }
}
