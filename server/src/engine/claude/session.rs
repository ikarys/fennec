//! The log Claude Code keeps of a conversation.

use fennec_engine::model::{Call, Tokens};
use fennec_engine::session::entry::{Entry, Picture};
use serde_json::Value;

use crate::engine::agent::session::{Kept, Way, blocks, is_name, lines, words};

/// How it keeps its sessions. The ones of the folder it works in, `/work`, are in `-work`.
pub static WAY: Way = Way {
    mark: "claude:",
    folder: "claude",
    logs: "projects",
    log: |logs, id| Some(logs.join("-work").join(format!("{id}.jsonl"))),
    last: last_answer,
    entries,
};

/// The lines of a log that are of the conversation itself: not of a helper, nor of the program.
fn told(log: &str) -> impl Iterator<Item = Value> {
    lines(log).filter(|line| line["isSidechain"] != true)
}

/// The last answer of a log, by its name.
fn last_answer(log: &str) -> Option<String> {
    let answers = told(log).filter(|line| line["type"] == "assistant");
    let names = answers.filter_map(|line| Some(line["uuid"].as_str()?.to_owned()));
    names.filter(|name| is_name(name)).last()
}

/// What a session holds, as our engine would have written it.
fn entries(kept: &Kept, id: &str, length: Option<u64>) -> Option<Vec<Entry>> {
    let log = kept.read(id, length)?;
    let mut entries = Vec::new();
    for line in told(&log) {
        let content = &line["message"]["content"];
        match line["type"].as_str() {
            Some("assistant") => entries.extend(blocks(content).filter_map(answered)),
            Some("user") if line["isCompactSummary"] == true => entries.push(Entry::Compacted {
                text: words(content),
            }),
            // Told by the program, not by the user.
            Some("user") if line["isMeta"] == true => {}
            Some("user") => {
                entries.extend(blocks(content).filter_map(returned));
                let text = words(content);
                if !text.is_empty() {
                    entries.push(Entry::Asked { text });
                }
            }
            _ => {}
        }
    }
    Some(entries)
}

/// A block of an answer.
fn answered(block: &Value) -> Option<Entry> {
    let text = |name: &str| block[name].as_str().unwrap_or_default().to_owned();
    let (mut said, mut thinking, mut calls) = (String::new(), String::new(), Vec::new());
    match block["type"].as_str()? {
        "text" => said = text("text"),
        "thinking" => thinking = text("thinking"),
        "tool_use" => calls.push(Call {
            id: text("id"),
            name: text("name"),
            arguments: block["input"].to_string(),
        }),
        _ => return None,
    }
    Some(Entry::Answered {
        text: said,
        thinking,
        calls,
        tokens: Tokens::default(),
    })
}

/// A block of what the tools gave.
fn returned(block: &Value) -> Option<Entry> {
    let call = block["tool_use_id"].as_str()?.to_owned();
    let content = &block["content"];
    let picture = blocks(content).any(|one| one["type"] == "image");
    Some(Entry::Returned {
        call,
        text: words(content),
        picture: picture.then(|| Picture {
            file: String::new(),
            mime: String::new(),
        }),
    })
}
