//! Reads the JSON object a model puts in its reply, tolerating what models do around it.

use std::ops::Range;

use serde_json::{Map, Value};

use crate::memory::Offered;
use crate::text::shorten;

/// What a model answers instead of starting big work: it wants to be asked for a plan.
pub const HANDOFF: &str = "[[HANDOFF]]";

/// What opens the next message a model expects from the user, at the end of its answer.
const NEXT: &str = "[[NEXT:";
/// Longest next message worth offering: it has to be read at a glance.
const NEXT_WIDTH: usize = 140;

/// What opens the name a model gives the session, at the end of its first answer.
const TITLE: &str = "[[TITLE:";
/// Longest name: it has to hold on a line of the tree.
const TITLE_WIDTH: usize = 60;

/// What opens a fact a model proposes to keep for the next sessions.
const KEEP: &str = "[[KEEP";
/// Everything that is written in an answer for Fennec, and not for the user.
const MARKS: [&str; 4] = [HANDOFF, NEXT, TITLE, KEEP];
/// The most facts taken from one answer.
const MOST_KEPT: usize = 12;

/// What opens an object, the way models write it.
const JSON: &str = "```json";
/// What delimits a block.
const FENCE: &str = "```";
/// What only an object written for Fennec holds.
const OURS: [&str; 4] = ["questions", "goal", "session", "status"];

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
    let (_, json) = locate(text).ok_or(ReplyError::Missing)?;
    match serde_json::from_str(&escape_controls(&text[json])) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err(ReplyError::Invalid("the reply is not an object".into())),
        Err(error) => Err(ReplyError::Invalid(error.to_string())),
    }
}

/// What a reply says around the object that [`object`] reads.
pub fn around(text: &str) -> String {
    let Some((whole, _)) = locate(text) else {
        return text.trim().to_owned();
    };
    let (before, after) = (text[..whole.start].trim(), text[whole.end..].trim());
    format!("{before}\n\n{after}").trim().to_owned()
}

/// Tells an answer from the next message it ends with, "" when there is none worth offering.
pub fn next_step(text: &str) -> (String, String) {
    let (said, next) = cut_out(text, NEXT);
    (said, offered(next))
}

/// Tells an answer from the name it gives the session, "" when it gives none.
pub fn name(text: &str) -> (String, String) {
    let (said, name) = cut_out(text, TITLE);
    let name = offered(name);
    (said, shorten(name.trim_end_matches('.'), TITLE_WIDTH))
}

/// Takes the last thing this mark opens out of a text. "" when there is none.
fn cut_out<'a>(text: &'a str, mark: &str) -> (String, &'a str) {
    let Some(start) = text.rfind(mark) else {
        return (text.to_owned(), "");
    };
    let after = &text[start + mark.len()..];
    // It sometimes forgets to close it: the line then ends it.
    let end = after.find("]]").or_else(|| after.find('\n'));
    let inside = &after[..end.unwrap_or(after.len())];
    let rest = end.map_or("", |end| after[end..].trim_start_matches("]]"));
    let said = format!("{}{rest}", &text[..start]);
    (said.trim().to_owned(), inside)
}

/// Tells an answer from the facts it proposes to keep for the next sessions.
pub fn to_keep(text: &str) -> (String, Vec<Offered>) {
    let (mut said, mut rest, mut offers) = (String::new(), text, Vec::new());
    while let Some(start) = rest.find(KEEP) {
        let after = &rest[start + KEEP.len()..];
        // It sometimes forgets to close it: the line then ends it.
        let line = after.find('\n').unwrap_or(after.len());
        let end = after[..line].find("]]");
        offers.extend(Offered::read(&after[..end.unwrap_or(line)]));
        said += &rest[..start];
        rest = &after[end.map_or(line, |end| end + "]]".len())..];
    }
    said += rest;
    offers.dedup();
    offers.truncate(MOST_KEPT);
    (said.trim().to_owned(), offers)
}

/// The part of an answer still being written that is for the user. It stops before what is written for Fennec, even when
/// only its beginning has come.
pub fn showable(text: &str) -> &str {
    let marks = MARKS.into_iter().filter_map(|mark| text.find(mark));
    let end = marks.chain(for_us(text)).min().unwrap_or(text.len());
    let text = &text[..end];
    let begun = |mark: &str| {
        let sizes = (1..mark.len()).rev();
        sizes
            .into_iter()
            .find(|size| text.ends_with(&mark[..*size]))
    };
    let held = MARKS.into_iter().chain([JSON]).filter_map(begun).max();
    text[..text.len() - held.unwrap_or_default()].trim()
}

/// Where the first object that is written for Fennec, or that may be, starts.
fn for_us(text: &str) -> Option<usize> {
    let (mut at, mut fenced) = (0, None);
    for line in text.split_inclusive('\n') {
        let start = line.trim_start();
        match fenced {
            None if start.starts_with(FENCE) => fenced = Some((at, start.starts_with(JSON))),
            None if start.starts_with('{') => return Some(at),
            Some((from, json)) if start.starts_with(FENCE) => {
                // An example for the user is a block like another, once it is known to be one.
                if json
                    && OURS
                        .iter()
                        .any(|key| text[from..at].contains(&format!("\"{key}\"")))
                {
                    return Some(from);
                }
                fenced = None;
            }
            _ => {}
        }
        at += line.len();
    }
    fenced.filter(|(_, json)| *json).map(|(from, _)| from)
}

/// A next message on one line, "" when it is too long to be read at a glance.
pub fn offered(next: &str) -> String {
    let line = next.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = line.trim_matches('"');
    if line.chars().count() > NEXT_WIDTH {
        return String::new();
    }
    line.to_owned()
}

/// Where the object stands, with what delimits it and without.
fn locate(text: &str) -> Option<(Range<usize>, Range<usize>)> {
    last_block(text).or_else(|| {
        let (start, end) = (text.find('{')?, text.rfind('}')? + 1);
        (end > start).then_some((start..end, start..end))
    })
}

/// The last closed ```json block, and its content.
fn last_block(text: &str) -> Option<(Range<usize>, Range<usize>)> {
    let (mut from, mut found) = (0, None);
    while let Some(at) = text[from..].find(JSON).map(|at| from + at) {
        let start = at + JSON.len();
        let Some(end) = text[start..].find(FENCE).map(|end| start + end) else {
            break;
        };
        from = end + FENCE.len();
        found = Some((at..from, start..end));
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
    fn the_facts_to_keep_leave_the_answer() {
        let said = "Done.\n\n[[KEEP images (Klein): no oil painting]]\n[[KEEP me: short answers\n[[NEXT: go on]]";
        let (text, offers) = to_keep(said);
        assert_eq!(next_step(&text), ("Done.".into(), "go on".into()));
        let told: Vec<_> = offers.iter().map(|one| (&*one.place, &*one.text)).collect();
        assert_eq!(
            told,
            [("images", "no oil painting"), ("me", "short answers")]
        );
        assert_eq!(to_keep("a [[KEEP nothing]] b"), ("a  b".into(), Vec::new()));
        let many = "[[KEEP me: x]] [[KEEP me: y]]".repeat(20);
        assert_eq!(to_keep(&many).1.len(), MOST_KEPT);
        for begun in ["Done. [[KE", "Done. [[KEEP me: sho"] {
            assert_eq!(showable(begun), "Done.");
        }
    }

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
    fn what_is_said_around_the_object_is_kept() {
        assert_eq!(around("Pick one.\n```json\n{}\n```\n"), "Pick one.");
        assert_eq!(around("a {\"b\": {}} c"), "a\n\nc");
        assert_eq!(around(" hello "), "hello");
    }

    #[test]
    fn the_next_step_is_told_from_the_answer() {
        let split = |text: &str| {
            let (said, next) = next_step(text);
            [said, next]
        };
        assert_eq!(split("Done."), ["Done.", ""]);
        assert_eq!(
            split("Done.\n\n[[NEXT: add  the\ntests]]"),
            ["Done.", "add the tests"]
        );
        assert_eq!(split("Done.\n[[NEXT: \"test it\""), ["Done.", "test it"]);
        assert_eq!(split("a [[NEXT: b]]\n{}"), ["a \n{}", "b"]);
        assert_eq!(split("Done. [[NEXT:]]"), ["Done.", ""]);
        let long = format!("Done. [[NEXT: {}]]", "x".repeat(141));
        assert_eq!(split(&long), ["Done.", ""]);
    }

    #[test]
    fn the_name_of_the_session_is_told_from_the_answer() {
        let (said, title) = name("Done.\n[[TITLE: Total  of the shop.]]\n[[NEXT: test it]]");
        assert_eq!(title, "Total of the shop");
        assert_eq!(next_step(&said), ("Done.".into(), "test it".into()));
        assert_eq!(name("Done."), ("Done.".into(), String::new()));
        let (_, long) = name(&format!("[[TITLE: {}]]", "word ".repeat(20)));
        assert!(long.chars().count() <= TITLE_WIDTH);
    }

    #[test]
    fn what_is_written_for_fennec_is_never_shown_even_half_arrived() {
        let answers = [
            "Done.\n[[NEXT: test it]]",
            "Done.\n[[TITLE: A test]]",
            "Done.\n[[HANDOFF]]",
            "Done.\n```json\n{\"questions\": []}\n```",
            "Done.\n{\"goal\": \"g\"}",
        ];
        for answer in answers {
            for end in 0..=answer.len() {
                assert!(
                    "Done.".starts_with(showable(&answer[..end])),
                    "{end} of {answer}"
                );
            }
            assert_eq!(showable(answer), "Done.");
        }
    }

    #[test]
    fn code_and_links_for_the_user_are_shown() {
        for text in [
            "A [link](a) then `x[0]`.",
            "```js\n{ a: 1 }\n```\nThat is all.",
            "```json\n{\"port\": 80}\n```\nPut this in it.",
        ] {
            assert_eq!(showable(text), text);
        }
        assert_eq!(
            showable("See:\n```json\n{\"port\""),
            "See:",
            "not known yet"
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
