//! What a tool of Claude Code came to, in the words of Fennec's log.

use fennec_core::changes::compare;
use fennec_core::mcp;
use fennec_core::step::{Detail, Form, Gave, Shot};
use fennec_engine::tools::args::Args;
use serde_json::{Map, Value, json};

use crate::engine::claude::command::LENDER;
use crate::engine::claude::session::{blocks, words};
use crate::engine::sandbox::WORK;

/// What a command that failed starts its result with, before its exit code.
const EXIT: &str = "Exit code ";
/// What the result of a command says when it was ended.
const TOO_LONG: &str = "Command timed out after";

/// A tool the model uses.
#[derive(Debug, Clone, Default)]
pub struct Used {
    /// What its result is matched with.
    pub id: String,
    /// The tool, as Fennec calls it.
    pub tool: String,
    /// What it is used on.
    pub title: String,
    /// What it is given.
    args: Args,
}

/// The name Fennec has for a tool: its log reads the same whatever the engine.
pub fn tool(name: &str) -> &str {
    match name {
        "Bash" => "shell",
        "Read" => "read",
        "Write" => "write",
        "Edit" | "NotebookEdit" => "edit",
        "Glob" => "glob",
        "Grep" => "grep",
        "WebFetch" => "web_fetch",
        "WebSearch" => "web_search",
        "Task" | "Agent" => "agent",
        _ => {
            let lent = name.strip_prefix("mcp__").and_then(mcp::parts);
            lent.filter(|(server, _)| *server == LENDER)
                .map_or(name, |(_, tool)| tool)
        }
    }
}

impl Used {
    /// Reads the block of an answer that asks for a tool.
    pub fn read(block: &Value) -> Option<Self> {
        let given: Map<String, Value> = block["input"].as_object().cloned().unwrap_or_default();
        let tool = tool(block["name"].as_str()?).to_owned();
        let args = Args::from(given);
        let title = if mcp::parts(&tool).is_some() && !args.all().is_empty() {
            // What another program is given says nothing by itself: it is told whole.
            json!(args.all()).to_string()
        } else {
            let brief = args.maybe_text("description").filter(|_| tool == "agent");
            brief.unwrap_or_else(|| args.subject()).to_owned()
        };
        Some(Self {
            id: block["id"].as_str()?.to_owned(),
            tool,
            title,
            args,
        })
    }

    /// What it came to. `result` is what the model reads of it, `told` what the program says of it besides.
    pub fn outcome(&self, result: &Value, told: &Value) -> (Gave, Detail) {
        let text = words(&result["content"]);
        let failed = result["is_error"] == true;
        let (gave, mut detail) = match self.tool.as_str() {
            "shell" => command(&text, failed, told),
            _ if failed => (Gave::Refused, Detail::new(Form::Plain, &text)),
            "read" => read(&text, told),
            "write" | "edit" => self.change(told),
            _ => (Gave::Nothing, Detail::new(Form::Plain, &text)),
        };
        detail.title.clone_from(&self.title);
        detail.picture = blocks(&result["content"]).find_map(picture);
        (gave, detail)
    }

    /// What became of a file.
    fn change(&self, told: &Value) -> (Gave, Detail) {
        let path = self.args.maybe_text("path").unwrap_or_default();
        let inside = path
            .strip_prefix(WORK)
            .and_then(|path| path.strip_prefix('/'));
        let path = inside.unwrap_or(path).to_owned();
        let hunks: Vec<&Value> = blocks(&told["structuredPatch"]).collect();
        let (added, removed, diff) = if hunks.is_empty() {
            let text = |names: [&str; 2]| names.iter().find_map(|name| told[name].as_str());
            let old = text(["originalFile", "original_file"]).unwrap_or_default();
            let new = text(["content", "updated_file"]).unwrap_or(old);
            compare(&path, old, new)
        } else {
            patched(&path, &hunks)
        };
        let gave = Gave::Changed {
            path,
            added,
            removed,
        };
        (gave, Detail::new(Form::Diff, &diff))
    }
}

/// What a command came to.
fn command(text: &str, failed: bool, told: &Value) -> (Gave, Detail) {
    let output = |text: &str| Detail::new(Form::Output, text);
    let silent = ["stdout", "stderr"].iter().all(|name| told[name] == "");
    if !failed {
        let gave = if told["interrupted"] == true {
            Gave::Cut
        } else {
            Gave::Exit { code: Some(0) }
        };
        return (gave, output(if silent { "" } else { text }));
    }
    let Some(ended) = text.strip_prefix(EXIT) else {
        return (Gave::Refused, output(text));
    };
    let (code, printed) = ended.split_once('\n').unwrap_or((ended, ""));
    let gave = if printed.contains(TOO_LONG) {
        Gave::Cut
    } else {
        Gave::Exit {
            code: code.trim().parse().ok(),
        }
    };
    (gave, output(printed))
}

/// What was read of a file.
fn read(text: &str, told: &Value) -> (Gave, Detail) {
    // The lines without their numbers. Its own count has one more, for the end of the last one.
    let content = told["file"]["content"].as_str();
    let gave = content.map_or(Gave::Nothing, |content| Gave::Counted {
        count: content.lines().count(),
    });
    (gave, Detail::new(Form::Plain, content.unwrap_or(text)))
}

/// The changes the program tells, as `git diff` would, with the lines written and taken away.
fn patched(path: &str, hunks: &[&Value]) -> (usize, usize, String) {
    let mut diff = format!("--- base/{path}\n+++ work/{path}\n");
    let (mut added, mut removed) = (0, 0);
    for hunk in hunks {
        let at = |name: &str| hunk[name].as_u64().unwrap_or_default();
        diff += &format!(
            "@@ -{},{} +{},{} @@\n",
            at("oldStart"),
            at("oldLines"),
            at("newStart"),
            at("newLines")
        );
        for line in blocks(&hunk["lines"]).filter_map(Value::as_str) {
            added += usize::from(line.starts_with('+'));
            removed += usize::from(line.starts_with('-'));
            diff += line;
            diff.push('\n');
        }
    }
    (added, removed, diff)
}

/// A picture a tool gave.
fn picture(block: &Value) -> Option<Shot> {
    let source = &block["source"];
    Some(Shot {
        mime: source["media_type"].as_str()?.to_owned(),
        data: source["data"].as_str()?.to_owned(),
    })
}
