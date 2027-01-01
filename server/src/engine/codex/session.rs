//! The log Codex keeps of a conversation.

use std::fs;
use std::path::{Path, PathBuf};

use fennec_core::mcp::Lent;
use fennec_engine::model::{Call, Tokens};
use fennec_engine::session::entry::{Entry, Picture};
use serde_json::Value;

use crate::engine::agent::session::{Kept, Way, blocks, is_name, lines, words};

/// How it keeps its sessions: by day, in `2027/01/31/rollout-<when>-<session>.jsonl`.
pub static WAY: Way = Way {
    mark: "codex:",
    folder: "codex",
    logs: "sessions",
    log: find,
    last: last_turn,
    entries,
};
/// How many folders deep the logs are.
const DEEP: usize = 3;
/// How many sessions are followed back, each one started from a point of the one before.
const MOST_BEFORE: usize = 50;

/// Finds the log of a session.
fn find(logs: &Path, id: &str) -> Option<PathBuf> {
    let end = format!("-{id}.jsonl");
    let mut folders = vec![logs.to_owned()];
    for _ in 0..DEEP {
        // A link is not a folder here: what runs in the sandbox could lead anywhere.
        let inside = folders
            .iter()
            .filter_map(|folder| fs::read_dir(folder).ok());
        let inside = inside.flatten().flatten();
        let real = inside.filter(|one| one.file_type().is_ok_and(|kind| kind.is_dir()));
        folders = real.map(|one| one.path()).collect();
    }
    let files = folders
        .iter()
        .filter_map(|folder| fs::read_dir(folder).ok());
    let mut names = files.flatten().flatten();
    names
        .find(|one| one.file_name().to_string_lossy().ends_with(&end))
        .map(|one| one.path())
}

/// The last turn of a log, by its name. `None` when it was cut: Codex does not start again from there.
fn last_turn(log: &str) -> Option<String> {
    let turn = |kind: &str| {
        let events = lines(log).filter(|line| line["payload"]["type"] == kind);
        let names = events.filter_map(|line| Some(line["payload"]["turn_id"].as_str()?.to_owned()));
        names.last()
    };
    turn("task_complete")
        .filter(|ended| is_name(ended) && Some(ended) == turn("task_started").as_ref())
}

/// Whether a session has all these tools: it keeps the ones it was started with.
pub fn has(kept: &Kept, id: &str, lent: &[Lent]) -> bool {
    if lent.is_empty() {
        return true;
    }
    let log = kept.read(id, None).unwrap_or_default();
    let first = lines(&log).next().unwrap_or_default();
    let tools = || blocks(&first["payload"]["dynamic_tools"]);
    lent.iter()
        .all(|one| tools().any(|tool| tool["name"] == one.name))
}

/// What a session holds, as our engine would have written it.
fn entries(kept: &Kept, id: &str, length: Option<u64>) -> Option<Vec<Entry>> {
    let mut logs = vec![lines(&kept.read(id, length)?).collect::<Vec<_>>()];
    // One that was started from a point of another does not repeat what it has of it.
    while let Some((before, until)) = logs.last().and_then(|log| came_from(log)) {
        let Some(log) = kept
            .read(&before, None)
            .filter(|_| logs.len() < MOST_BEFORE)
        else {
            break;
        };
        logs.push(
            lines(&log)
                .filter(|line| line["ordinal"].as_u64().is_some_and(|at| at < until))
                .collect(),
        );
    }
    let all = logs.iter().rev().flatten();
    Some(all.filter_map(entry).collect())
}

/// The session a log goes on from, and how many of its lines it has.
fn came_from(log: &[Value]) -> Option<(String, u64)> {
    let first = log.first()?;
    let id = first["payload"]["forked_from_id"].as_str()?;
    is_name(id).then_some(())?;
    Some((id.to_owned(), first["ordinal"].as_u64()?))
}

/// A line of a log. The ones that only say again what another one does are left out.
fn entry(line: &Value) -> Option<Entry> {
    let one = &line["payload"];
    let text = |name: &str| one[name].as_str().unwrap_or_default().to_owned();
    let (mut said, mut thinking, mut calls) = (String::new(), String::new(), Vec::new());
    match (
        line["type"].as_str()?,
        one["type"].as_str().unwrap_or_default(),
    ) {
        // What Codex itself tells the model is a message of the user too: only this one is theirs.
        ("event_msg", "item_completed") if one["item"]["type"] == "UserMessage" => {
            return Some(Entry::Asked {
                text: words(&one["item"]["content"]),
            });
        }
        ("compacted", _) => {
            return Some(Entry::Compacted {
                text: text("message"),
            });
        }
        ("response_item", "message") if one["role"] == "assistant" => said = words(&one["content"]),
        ("response_item", "reasoning") => thinking = words(&one["summary"]),
        ("response_item", "function_call" | "custom_tool_call") => calls.push(Call {
            id: text("call_id"),
            name: text("name"),
            arguments: text("arguments") + &text("input"),
        }),
        ("response_item", "function_call_output" | "custom_tool_call_output") => {
            let output = &one["output"];
            let picture = blocks(output).any(|block| block["type"] == "input_image");
            return Some(Entry::Returned {
                call: text("call_id"),
                text: words(output),
                picture: picture.then(|| Picture {
                    file: String::new(),
                    mime: String::new(),
                }),
            });
        }
        _ => return None,
    }
    Some(Entry::Answered {
        text: said,
        thinking,
        calls,
        tokens: Tokens::default(),
    })
}
