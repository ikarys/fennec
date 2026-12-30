//! Small text helpers shared by the domain.

use serde_json::{Deserializer, Value};

/// Collapses blanks and cuts at a word, so that the result holds in `width` characters.
///
/// A single word longer than `width` is cut inside.
pub fn shorten(text: &str, width: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let whole = words.join(" ");
    if whole.chars().count() <= width {
        return whole;
    }
    let mut kept = String::new();
    for word in words {
        let gap = usize::from(!kept.is_empty());
        if kept.chars().count() + gap + word.chars().count() + 1 > width {
            break;
        }
        if gap == 1 {
            kept.push(' ');
        }
        kept.push_str(word);
    }
    if kept.is_empty() {
        kept = whole.chars().take(width.saturating_sub(1)).collect();
    }
    kept.push('…');
    kept
}

/// `count` with its word, plural when needed: "1 file", "3 files".
pub fn plural(count: usize, word: &str) -> String {
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}

/// The last `max` characters of a text.
pub fn tail(text: &str, max: usize) -> &str {
    let skipped = text.chars().count().saturating_sub(max);
    text.char_indices()
        .nth(skipped)
        .map_or("", |(at, _)| &text[at..])
}

/// The first `max` characters of a text.
pub fn head(text: &str, max: usize) -> &str {
    text.char_indices()
        .nth(max)
        .map_or(text, |(at, _)| &text[..at])
}

/// What went wrong, with the words of a server in place of the JSON it wrapped them in.
pub fn complaint(raw: &str) -> String {
    let Some((before, json)) = raw.find('{').map(|at| raw.split_at(at)) else {
        return raw.to_owned();
    };
    let mut read = Deserializer::from_str(json).into_iter::<Value>();
    let Some(Ok(body)) = read.next() else {
        return raw.to_owned();
    };
    let places = ["/error/message", "/error", "/message", "/detail"];
    let words = places
        .iter()
        .find_map(|place| body.pointer(place)?.as_str())
        .filter(|words| !words.trim().is_empty());
    words.map_or_else(
        || raw.to_owned(),
        |words| format!("{before}{}{}", words.trim(), &json[read.byte_offset()..]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shorten_cuts_at_a_word() {
        assert_eq!(shorten("  one\n two  ", 20), "one two");
        assert_eq!(shorten("one two three", 9), "one two…");
        assert_eq!(shorten("abcdefgh", 4), "abc…");
        assert_eq!(shorten("", 4), "");
    }

    #[test]
    fn head_and_tail_count_characters_not_bytes() {
        assert_eq!(tail("héé", 2), "éé");
        assert_eq!(head("héé", 2), "hé");
        assert_eq!((tail("a", 5), head("a", 5)), ("a", "a"));
        assert_eq!((tail("", 0), head("ab", 0)), ("", ""));
    }

    #[test]
    fn a_complaint_is_read_out_of_its_json() {
        for (raw, words) in [
            (
                r#"HTTP 500: {"error": {"message": "no memory", "code": 500}}"#,
                "HTTP 500: no memory",
            ),
            (
                r#"HTTP 500: {"error": "no memory"} (twice)"#,
                "HTTP 500: no memory (twice)",
            ),
            (r#"{"detail": "not found"}"#, "not found"),
            (r#"HTTP 500: {"code": 1}"#, r#"HTTP 500: {"code": 1}"#),
            (r#"HTTP 500: {"error": "cut"#, r#"HTTP 500: {"error": "cut"#),
            ("no {braces} here", "no {braces} here"),
            ("overflow", "overflow"),
        ] {
            assert_eq!(complaint(raw), words);
        }
    }

    #[test]
    fn plural_follows_the_count() {
        assert_eq!(
            (plural(1, "file"), plural(0, "file")),
            ("1 file".into(), "0 files".into())
        );
    }
}
