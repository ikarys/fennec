//! The conversation the model reads, made from the log.
//!
//! What was sent once is sent again as it was: the model server then reuses what it already read.

use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::model::Call;
use crate::session::entry::{Entry, Picture};

/// Most pictures sent at once.
pub(super) const PICTURES_SENT: usize = 6;
/// Pictures dropped together when there are too many: dropping one each time would change the start of the prompt,
/// thus read it all again, each time.
const PICTURES_DROPPED: usize = 3;
/// What stands for a picture that is no longer sent.
const PICTURE_GONE: &str = "[This picture is no longer shown. Read the file again to see it.]";
/// Goes between a request that was never answered and the next one: joined alone, the model answers both, and lists them.
const UNANSWERED: &str = "[You gave no answer to what is above: the user stopped it, or it failed. Leave it, unless what \
                          follows speaks of it. Now the user says:]";
/// Characters of a token, on the low side: better make room too early than too late.
const TOKEN: usize = 3;
/// Tokens of a picture, on the high side.
pub(super) const PICTURE_TOKENS: usize = 1500;

/// The messages of the chat API, from the last summary on.
pub fn messages(entries: &[Entry], pictures: &Path) -> Vec<Value> {
    let entries = since_summary(entries);
    let shown = entries.iter().filter_map(picture).count();
    let mut dropped = shown
        .saturating_sub(PICTURES_SENT)
        .next_multiple_of(PICTURES_DROPPED);
    let mut messages = Vec::new();
    let mut before: Option<&Entry> = None;
    for entry in entries {
        if let (Some(Entry::Asked { .. }), Entry::Asked { .. }) = (before, entry) {
            say(&mut messages, UNANSWERED);
        }
        before = Some(entry);
        match entry {
            Entry::Asked { text } | Entry::Nudged { text } | Entry::Compacted { text } => {
                say(&mut messages, text);
            }
            Entry::Answered {
                text,
                thinking,
                calls,
                ..
            } => messages.push(answered(text, thinking, calls)),
            Entry::Returned {
                call,
                text,
                picture,
            } => {
                let shown = picture.as_ref().filter(|_| dropped == 0);
                if picture.is_some() {
                    dropped = dropped.saturating_sub(1);
                }
                let content = match (picture, shown.and_then(|picture| load(picture, pictures))) {
                    (_, Some(url)) => json!([
                        { "type": "text", "text": text },
                        { "type": "image_url", "image_url": { "url": url } },
                    ]),
                    (Some(_), None) => format!("{text}\n{PICTURE_GONE}").into(),
                    (None, None) => text.as_str().into(),
                };
                messages.push(json!({ "role": "tool", "tool_call_id": call, "content": content }));
            }
        }
    }
    messages
}

/// About how many tokens a text holds.
pub fn estimated(text: &str) -> usize {
    text.len() / TOKEN
}

/// About how many tokens the next prompt holds: the last size the server gave, and what came since. Until it gave one,
/// `around` is added for what goes with the entries: the rules and the tools, which no summary makes smaller.
pub fn size(entries: &[Entry], around: u64) -> u64 {
    let mut since = 0;
    for entry in since_summary(entries).iter().rev() {
        match entry {
            Entry::Answered { tokens, .. } if tokens.total() > 0 => {
                return tokens.total() + since as u64;
            }
            _ => since += weight(entry),
        }
    }
    around + since as u64
}

/// The calls of the last answer that have no result.
pub fn open_calls(entries: &[Entry]) -> Vec<String> {
    let last = entries
        .iter()
        .rposition(|entry| matches!(entry, Entry::Answered { calls, .. } if !calls.is_empty()));
    let Some((Entry::Answered { calls, .. }, after)) =
        last.and_then(|last| entries[last..].split_first())
    else {
        return Vec::new();
    };
    let is_closed = |id: &str| {
        after
            .iter()
            .any(|entry| matches!(entry, Entry::Returned { call, .. } if call == id))
    };
    calls
        .iter()
        .filter(|call| !is_closed(&call.id))
        .map(|call| call.id.clone())
        .collect()
}

/// The entries that still count: a summary replaces all that comes before.
pub(super) fn since_summary(entries: &[Entry]) -> &[Entry] {
    let last = entries
        .iter()
        .rposition(|entry| matches!(entry, Entry::Compacted { .. }));
    &entries[last.unwrap_or(0)..]
}

/// Adds something said to the model. Two in a row are one message: some models refuse two.
pub fn say(messages: &mut Vec<Value>, text: &str) {
    match messages.last_mut() {
        Some(last) if last["role"] == "user" => {
            let said = last["content"].as_str().unwrap_or_default();
            last["content"] = format!("{said}\n\n{text}").into();
        }
        _ => messages.push(json!({ "role": "user", "content": text })),
    }
}

/// The message of an answer of the model.
fn answered(text: &str, thinking: &str, calls: &[Call]) -> Value {
    let mut message = json!({ "role": "assistant", "content": text });
    if !thinking.is_empty() {
        message["reasoning_content"] = thinking.into();
    }
    if !calls.is_empty() {
        let calls = calls.iter().map(|call| {
            json!({
                "id": call.id,
                "type": "function",
                "function": { "name": call.name, "arguments": call.arguments },
            })
        });
        message["tool_calls"] = calls.collect();
    }
    message
}

/// The picture of an entry.
fn picture(entry: &Entry) -> Option<&Picture> {
    match entry {
        Entry::Returned { picture, .. } => picture.as_ref(),
        _ => None,
    }
}

/// A picture as an address that holds it whole. `None` when its file is gone.
fn load(picture: &Picture, folder: &Path) -> Option<String> {
    let bytes = std::fs::read(folder.join(&picture.file)).ok()?;
    Some(format!(
        "data:{};base64,{}",
        picture.mime,
        STANDARD.encode(bytes)
    ))
}

/// About how many tokens an entry holds.
fn weight(entry: &Entry) -> usize {
    match entry {
        Entry::Asked { text } | Entry::Nudged { text } | Entry::Compacted { text } => {
            text.len() / TOKEN
        }
        Entry::Answered {
            text,
            thinking,
            calls,
            ..
        } => {
            let calls = calls.iter().map(|call| call.arguments.len());
            (text.len() + thinking.len() + calls.sum::<usize>()) / TOKEN
        }
        Entry::Returned { text, picture, .. } => {
            text.len() / TOKEN + picture.as_ref().map_or(0, |_| PICTURE_TOKENS)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Tokens;

    fn asked(text: &str) -> Entry {
        Entry::Asked { text: text.into() }
    }

    fn answered_with(calls: &[&str], total: u64) -> Entry {
        let call = |id: &&str| Call {
            id: (*id).into(),
            name: "read".into(),
            arguments: r#"{"path": "a"}"#.into(),
        };
        Entry::Answered {
            text: "ok".into(),
            thinking: "hm".into(),
            calls: calls.iter().map(call).collect(),
            tokens: Tokens {
                read: total,
                ..Tokens::default()
            },
        }
    }

    fn returned(call: &str, picture: Option<&str>) -> Entry {
        Entry::Returned {
            call: call.into(),
            text: "result".into(),
            picture: picture.map(|file| Picture {
                file: file.into(),
                mime: "image/png".into(),
            }),
        }
    }

    #[test]
    fn a_call_is_sent_back_as_it_was_written() {
        let log = [asked("go"), answered_with(&["a"], 9), returned("a", None)];
        let sent = messages(&log, Path::new("/nowhere"));
        assert_eq!(
            sent[1]["tool_calls"][0]["function"]["arguments"],
            r#"{"path": "a"}"#
        );
        assert_eq!(sent[1]["reasoning_content"], "hm");
        assert_eq!(
            sent[2],
            json!({ "role": "tool", "tool_call_id": "a", "content": "result" })
        );
    }

    #[test]
    fn a_summary_replaces_what_came_before() {
        let summary = Entry::Compacted { text: "sum".into() };
        let sent = messages(
            &[asked("old"), summary, answered_with(&[], 1), asked("new")],
            Path::new("/nowhere"),
        );
        let said: Vec<_> = sent.iter().map(|message| &message["content"]).collect();
        assert_eq!(said, ["sum", "ok", "new"]);
    }

    #[test]
    fn a_request_that_was_stopped_is_left_in_one_message_with_the_next() {
        let content = format!("one\n\n{UNANSWERED}\n\ntwo");
        let sent = messages(&[asked("one"), asked("two")], Path::new("/nowhere"));
        assert_eq!(sent, [json!({ "role": "user", "content": content })]);
        let heard = [answered_with(&["a"], 1), returned("a", None), asked("two")];
        let sent = messages(&heard, Path::new("/nowhere"));
        assert_eq!(sent[2]["content"], "two", "heard while it works");
    }

    #[test]
    fn old_pictures_leave_three_at_a_time() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("p"), b"x").unwrap();
        let sent = |count: usize| {
            let log: Vec<Entry> = (0..count).map(|_| returned("a", Some("p"))).collect();
            let kept = messages(&log, folder.path());
            let shown: Vec<bool> = kept
                .iter()
                .map(|message| message["content"].is_array())
                .collect();
            assert!(shown.is_sorted(), "the last ones are kept");
            shown.into_iter().filter(|shown| *shown).count()
        };
        assert_eq!([6, 7, 8, 9, 10].map(sent), [6, 4, 5, 6, 4]);
    }

    #[test]
    fn a_lost_picture_is_told() {
        let sent = messages(&[returned("a", Some("gone"))], Path::new("/nowhere"));
        assert_eq!(sent[0]["content"], format!("result\n{PICTURE_GONE}"));
    }

    #[test]
    fn the_size_is_the_last_known_one_and_what_came_since() {
        let log = [
            asked("go"),
            answered_with(&["a"], 1000),
            returned("a", Some("p")),
        ];
        assert_eq!(size(&log, 40), 1000 + 2 + PICTURE_TOKENS as u64);
        assert_eq!(size(&[asked("123456")], 40), 42);
        let summary = Entry::Compacted { text: "123".into() };
        assert_eq!(size(&[answered_with(&[], 5000), summary], 40), 41);
    }

    #[test]
    fn only_the_calls_without_a_result_are_open() {
        let log = [
            answered_with(&["old"], 1),
            answered_with(&["a", "b"], 1),
            returned("a", None),
        ];
        assert_eq!(open_calls(&log), ["b"]);
        assert!(open_calls(&[asked("go")]).is_empty());
    }
}
