//! Reads the arguments of a call. Local models sometimes break the JSON: it is mended when nothing can be lost.

use serde_json::{Map, Value};

/// Reads arguments, mended when needed. The error is for the model.
pub fn read(raw: &str) -> Result<Map<String, Value>, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(Map::new());
    }
    let error = match serde_json::from_str(raw) {
        Ok(map) => return Ok(map),
        Err(error) => error,
    };
    mend(raw)
        .and_then(|mended| serde_json::from_str(&mended).ok())
        .ok_or_else(|| {
            format!(
                "The arguments are not valid JSON ({error}), so nothing was done. Write the call again. If a text is \
                 very long, do it in several smaller calls."
            )
        })
}

/// Stands for arguments whose end is lost: never valid, never mended.
pub const UNFINISHED: &str = "unfinished";

/// Whether arguments are valid as they were written.
pub fn are_valid(raw: &str) -> bool {
    raw.trim().is_empty() || serde_json::from_str::<Map<String, Value>>(raw).is_ok()
}

/// Arguments as they can be sent back: as they were written when they are valid, else mended, else empty. The model
/// server refuses a conversation that holds anything else.
pub fn sendable(raw: &str) -> String {
    match serde_json::from_str::<Map<String, Value>>(raw) {
        Ok(_) => raw.into(),
        Err(_) => Value::from(read(raw).unwrap_or_default()).to_string(),
    }
}

/// Escapes line breaks, and what else cannot be bare in texts, drops commas before a closing, and closes what was left open.
///
/// `None` when a text is not closed: its end is lost, and half a file must not be written. The same when a line break
/// follows a backslash: what was meant is not known.
fn mend(raw: &str) -> Option<String> {
    let mut mended = String::with_capacity(raw.len());
    let mut open = Vec::new();
    let (mut in_text, mut escaped) = (false, false);
    for c in raw.chars() {
        if in_text {
            match c {
                _ if escaped && c < ' ' => return None,
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_text = false,
                _ => {}
            }
            if c < ' ' {
                mended.push_str(&format!("\\u{:04x}", u32::from(c)));
            } else {
                mended.push(c);
            }
            continue;
        }
        match c {
            '"' => in_text = true,
            '{' => open.push('}'),
            '[' => open.push(']'),
            '}' | ']' => {
                drop_comma(&mut mended);
                if open.pop() != Some(c) {
                    return None;
                }
            }
            _ => {}
        }
        mended.push(c);
    }
    if in_text {
        return None;
    }
    drop_comma(&mut mended);
    mended.extend(open.into_iter().rev());
    Some(mended)
}

/// Removes a comma that nothing follows.
fn drop_comma(text: &mut String) {
    let kept = text.trim_end();
    if let Some(kept) = kept.strip_suffix(',') {
        text.truncate(kept.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(raw: &str) -> String {
        Value::from(read(raw).unwrap()).to_string()
    }

    #[test]
    fn valid_arguments_are_left_as_they_are() {
        assert_eq!(text(r#"{"a":"x\ny, ]"}"#), r#"{"a":"x\ny, ]"}"#);
        assert_eq!(text("  "), "{}");
    }

    #[test]
    fn common_mistakes_are_mended() {
        assert_eq!(text("{\"a\":\"x\n\ty\"}"), r#"{"a":"x\n\ty"}"#);
        assert_eq!(text(r#"{"a":[1,2,],}"#), r#"{"a":[1,2]}"#);
        assert_eq!(text(r#"{"a":{"b":1"#), r#"{"a":{"b":1}}"#);
    }

    #[test]
    fn nothing_of_a_text_is_lost() {
        let read = read("{\"a\":\"\u{1b}[1m\u{7f}\u{85}\n\"}").unwrap();
        assert_eq!(read["a"], "\u{1b}[1m\u{7f}\u{85}\n");
        assert!(super::read("{\"command\":\"ls \\\ntmp\"}").is_err());
        assert!(super::read(UNFINISHED).is_err() && !are_valid(UNFINISHED));
    }

    #[test]
    fn a_text_without_an_end_is_refused() {
        let error = read(r#"{"path":"a","content":"half a fi"#).unwrap_err();
        assert!(error.contains("nothing was done"));
        assert!(read(r#"{"a":1]"#).is_err() && read("[1]").is_err());
    }
}
