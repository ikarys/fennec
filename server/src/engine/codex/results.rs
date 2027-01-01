//! What Codex does, one of its items at a time, in the words of Fennec's log.

use fennec_core::changes::compare;
use fennec_core::step::{COMPACT, Detail, Form, Gave, Shot};
use fennec_engine::tools::args::Args;
use serde_json::Value;

use crate::engine::agent::session::{blocks, words};
use crate::engine::agent::steps::{Outcome, title};
use crate::engine::sandbox::WORK;

/// What is shown of a summary: Codex keeps it where only its models read it.
const SUMMED_UP: &str = "Codex does not show its summary.";

/// A step of Fennec's log made from an item. An item that changes several files makes several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// Its name.
    pub id: String,
    /// The tool, as Fennec calls it.
    pub tool: String,
    /// What it is used on.
    pub title: String,
}

impl Shown {
    /// Its line in the log.
    pub fn line(&self) -> String {
        format!("{} {}", self.tool, self.title)
            .trim_end()
            .to_owned()
    }
}

/// The steps an item makes. None when it is not something Codex does, or not known yet.
pub fn shown(item: &Value) -> Vec<Shown> {
    let Some(id) = item["id"].as_str() else {
        return Vec::new();
    };
    let text = |name: &str| item[name].as_str().unwrap_or_default();
    let one = |tool: &str, title: &str| {
        vec![Shown {
            id: id.into(),
            tool: tool.into(),
            title: title.into(),
        }]
    };
    match text("type") {
        "commandExecution" => one("shell", &command(text("command"))),
        "fileChange" => {
            let changes = blocks(&item["changes"]).enumerate();
            let step = |(at, change): (usize, &Value)| Shown {
                id: part(id, at),
                tool: if change["kind"]["type"] == "add" {
                    "write".into()
                } else {
                    "edit".into()
                },
                title: change["path"].as_str().unwrap_or_default().into(),
            };
            changes.map(step).collect()
        }
        "dynamicToolCall" => {
            let args = Args::from(item["arguments"].as_object().cloned().unwrap_or_default());
            one(text("tool"), &title(text("tool"), &args))
        }
        // It starts without saying what it looks for.
        "webSearch" => match searched(item) {
            "" => Vec::new(),
            what => one("web_search", what),
        },
        "imageView" => one("read", text("path")),
        "subAgentActivity" if text("kind") == "started" => {
            let path = text("agentPath");
            one("agent", path.rsplit('/').next().unwrap_or(path))
        }
        "contextCompaction" => one(COMPACT, ""),
        _ => Vec::new(),
    }
}

/// What the steps of an item came to, in the same order. `exit` is the code of a lent command.
pub fn outcomes(item: &Value, exit: Option<i32>) -> Vec<Outcome> {
    if item["type"] == "fileChange" {
        let changes = blocks(&item["changes"]);
        let done = item["status"] == "completed";
        return changes.map(|change| changed(change, done)).collect();
    }
    let (gave, detail) = match item["type"].as_str().unwrap_or_default() {
        "commandExecution" => {
            let code = item["exitCode"]
                .as_i64()
                .and_then(|code| i32::try_from(code).ok());
            let gave = if item["status"] == "declined" {
                Gave::Refused
            } else {
                Gave::Exit { code }
            };
            let output = item["aggregatedOutput"].as_str().unwrap_or_default();
            (gave, Detail::new(Form::Output, output))
        }
        "dynamicToolCall" => {
            let content = &item["contentItems"];
            let gave = match exit {
                Some(code) => Gave::Exit { code: Some(code) },
                None if item["success"] == true => Gave::Nothing,
                None => Gave::Refused,
            };
            let detail = Detail {
                picture: blocks(content).find_map(picture),
                ..Detail::new(Form::Plain, &words(content))
            };
            (gave, detail)
        }
        "contextCompaction" => (Gave::Nothing, Detail::new(Form::Plain, SUMMED_UP)),
        _ => (Gave::Nothing, Detail::default()),
    };
    vec![Outcome {
        ms: item["durationMs"].as_u64(),
        gave,
        detail,
    }]
}

/// The name of the step of one file of an item.
fn part(id: &str, at: usize) -> String {
    format!("{id}/{at}")
}

/// The command the model asked for, without the shell Codex runs it with.
fn command(line: &str) -> String {
    match shlex::split(line).as_deref() {
        Some([_, flag, command]) if flag.starts_with('-') => command.clone(),
        _ => line.into(),
    }
}

/// What a search looks for, or the page it opens.
fn searched(item: &Value) -> &str {
    let action = &item["action"];
    let places = [&item["query"], &action["url"], &action["query"]];
    let mut texts = places.into_iter().filter_map(Value::as_str);
    texts.find(|text| !text.is_empty()).unwrap_or_default()
}

/// What became of one file.
fn changed(change: &Value, done: bool) -> Outcome {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let (path, diff) = (inside(&text(&change["path"])), text(&change["diff"]));
    let moved = change["kind"]["move_path"].as_str().map(inside);
    // Codex tells a new or deleted file whole, and only the changes of another.
    let (added, removed, told) = match change["kind"]["type"].as_str() {
        Some("add") => compare(&path, "", &diff),
        Some("delete") => compare(&path, &diff, ""),
        _ => {
            let count = |sign: char| diff.lines().filter(|line| line.starts_with(sign)).count();
            let to = moved.as_ref().unwrap_or(&path);
            let told = format!("--- base/{path}\n+++ work/{to}\n{diff}");
            (count('+'), count('-'), told)
        }
    };
    Outcome {
        ms: None,
        gave: if done {
            Gave::Changed {
                path: moved.unwrap_or(path),
                added,
                removed,
            }
        } else {
            Gave::Refused
        },
        detail: Detail::new(Form::Diff, &told),
    }
}

/// A path from the folder of the work, as it is when it is elsewhere.
fn inside(path: &str) -> String {
    let inside = path.strip_prefix(WORK);
    let inside = inside.and_then(|path| path.strip_prefix('/'));
    inside.unwrap_or(path).to_owned()
}

/// A picture a lent tool gave.
fn picture(block: &Value) -> Option<Shot> {
    let (mime, data) = block["imageUrl"]
        .as_str()?
        .strip_prefix("data:")?
        .split_once(";base64,")?;
    Some(Shot {
        mime: mime.into(),
        data: data.into(),
    })
}
