//! The borrowed engine: opencode, driven one turn at a time, with a configuration of its own.

use std::io;
use std::path::Path;
use std::time::Duration;

use fennec_core::conversation::Usage;
use fennec_core::prompts;
use fennec_core::text::{head, tail};
use serde_json::{Value, json};

use crate::config::Config;
use crate::engine::model::{CONTEXT, Model, Status};
use crate::engine::process::{self, Ended};
use crate::engine::sandbox::{Sandbox, View};
use crate::engine::{Ask, Checked, Engine, Reply, usage};
use crate::models::efforts;
use crate::profile::timing;
use crate::stop::Stop;

/// Longest line said about a tool.
const STEP_WIDTH: usize = 160;
/// Characters kept of what a check printed.
const OUTPUT_KEPT: usize = 3000;
/// What a tool is used on, by order of interest.
const DETAILS: [&str; 6] = ["command", "path", "filePath", "pattern", "query", "url"];

/// opencode in its sandbox.
#[derive(Debug)]
pub struct OpenCode {
    /// Where it runs.
    sandbox: Sandbox,
}

impl OpenCode {
    /// Finds what it needs on this machine.
    pub fn new(config: &Config) -> io::Result<Self> {
        Ok(Self {
            sandbox: Sandbox::new(&config.home, &config.opencode)?,
        })
    }

    /// Writes its configuration, at each turn so that older conversations get the current one.
    fn configure(&self, ask: &Ask<'_>) -> io::Result<()> {
        let memory = ask.memory;
        let config = memory.join("cfg/opencode");
        for folder in [
            &config,
            &memory.join("data"),
            &memory.join("state"),
            &memory.join("cache"),
        ] {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(
            config.join("opencode.json"),
            serde_json::to_vec_pretty(&settings(ask))?,
        )?;
        std::fs::write(config.join("AGENTS.md"), self.rules(ask.model))
    }

    /// Its standing rules.
    fn rules(&self, model: &Model) -> String {
        let Model { url, id } = model;
        let rules = prompts::fill(
            prompts::RULES,
            &[("url", url), ("model", id), ("props", &model.props_url())],
        );
        if self.sandbox.has_browser() {
            rules + prompts::LOOK_RULES
        } else {
            rules
        }
    }

    /// Runs one turn, for what can fail before it starts.
    fn turn(
        &self,
        ask: &Ask<'_>,
        on_step: &mut dyn FnMut(String),
        stop: &Stop,
    ) -> io::Result<Reply> {
        self.configure(ask)?;
        let view = View::open(ask.work, ask.throwaway)?;
        let mut command = self.sandbox.command(view.path(), Some(ask.memory));
        command.args([
            "opencode",
            "run",
            "--standalone",
            "--auto",
            "--format",
            "json",
        ]);
        match ask.session {
            Some(session) => command.args(["--session", session]),
            // A title of our own: otherwise it asks the model for one first, and the answer waits behind it.
            None => command.args(["--title", "conversation"]),
        };
        command.arg("--").arg(ask.prompt);
        let mut heard = Heard {
            session: ask.session.map(Into::into),
            ..Heard::default()
        };
        let ended = process::run(
            &mut command,
            &mut |line| heard.line(&line, on_step),
            stop,
            ask.timeout,
        )?;
        Ok(heard.reply(&ended))
    }
}

impl Engine for OpenCode {
    fn ask(&self, ask: &Ask<'_>, on_step: &mut dyn FnMut(String), stop: &Stop) -> Reply {
        let _span = timing::span("engine turn");
        self.turn(ask, on_step, stop).unwrap_or_else(|error| Reply {
            text: Err(error.to_string()),
            session: ask.session.map(Into::into),
        })
    }

    fn check(
        &self,
        command: &str,
        work: &Path,
        stop: &Stop,
        timeout: Duration,
    ) -> io::Result<Checked> {
        let _span = timing::span("proof command");
        let view = View::open(work, true)?;
        let mut printed = String::new();
        let mut sandboxed = self.sandbox.command(view.path(), None);
        sandboxed.args(["bash", "-c", command]);
        let ended = process::run(
            &mut sandboxed,
            &mut |line| printed.push_str(&line),
            stop,
            timeout,
        )?;
        let output = format!(
            "{}\n{}",
            tail(&printed, OUTPUT_KEPT).trim_end(),
            ended.errors
        )
        .trim()
        .to_owned();
        let passed = ended.code == Some(0);
        let ending = ended.code.map_or("stopped, or too long".into(), |code| {
            format!("exit code {code}, no output")
        });
        Ok(Checked {
            passed,
            output: if output.is_empty() { ending } else { output },
        })
    }

    fn serve(
        &self,
        work: &Path,
        port: u16,
        on_line: &mut dyn FnMut(String),
        stop: &Stop,
    ) -> io::Result<()> {
        let view = View::open(work, true)?;
        let mut command = self.sandbox.command(view.path(), None);
        command.args([
            "env",
            &format!("PORT={port}"),
            "bash",
            "-c",
            "exec bash preview.sh 2>&1",
        ]);
        process::run(&mut command, on_line, stop, Duration::MAX).map(drop)
    }

    fn usage(&self, memory: &Path, session: Option<&str>) -> Option<Usage> {
        usage::read(memory, session)
    }

    fn reachable(&self, model: &Model) -> bool {
        model.reachable()
    }

    fn status(&self, model: &Model) -> Status {
        model.status()
    }
}

/// The local model only, nothing from the user's own setup.
fn settings(ask: &Ask<'_>) -> Value {
    let mut permission = json!({ "question": "deny" });
    if !ask.shell {
        permission["bash"] = "deny".into();
    }
    let Model { url, id } = ask.model;
    // What the engine does not know, it passes on as it is.
    let options = match ask.effort {
        "" => json!({}),
        effort => json!({ "chat_template_kwargs": efforts::asked(effort) }),
    };
    json!({
        "$schema": "https://opencode.ai/config.json",
        "model": "local/model", "small_model": "local/model", "autoupdate": false, "share": "disabled",
        // Without a provider, or with the question tool, the engine waits for an answer in a window nobody
        // sees here, and the whole reply is lost. "random" is Exa or Parallel, without a key.
        "websearch": { "provider": "random" }, "permission": permission,
        // Else it offers the model its own hosted ones, to draw pictures: what the user asks would leave the machine.
        "enabled_providers": ["local"],
        "provider": { "local": {
            "npm": "@ai-sdk/openai-compatible", "name": "local",
            "options": { "baseURL": url, "apiKey": "none" },
            "models": { "model": {
                "id": id, "name": id, "tool_call": true, "reasoning": true, "attachment": true,
                "modalities": { "input": ["text", "image"], "output": ["text"] },
                "limit": { "context": CONTEXT, "output": 16384 }, "options": options,
            } },
        } },
    })
}

/// What the engine said so far.
#[derive(Debug, Default)]
struct Heard {
    /// Its texts since its last tool: what comes before one is narration, not the answer.
    texts: Vec<String>,
    /// Its session.
    session: Option<String>,
    /// What it complained about.
    error: String,
}

impl Heard {
    /// Reads one event. A line that is not one is ignored.
    fn line(&mut self, line: &str, on_step: &mut dyn FnMut(String)) {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            return;
        };
        if let Some(session) = event["sessionID"].as_str() {
            self.session = Some(session.into());
        }
        let part = &event["part"];
        match event["type"].as_str() {
            Some("text") => self.texts.extend(
                part["text"]
                    .as_str()
                    .filter(|text| !text.is_empty())
                    .map(Into::into),
            ),
            Some("tool_use") => {
                self.texts.clear();
                on_step(step(part));
            }
            Some("error") => {
                self.error = head(&event.get("error").unwrap_or(&event).to_string(), 600).to_owned()
            }
            _ => {}
        }
    }

    /// The answer, once the engine ended.
    fn reply(self, ended: &Ended) -> Reply {
        let text = self.texts.join("\n\n").trim().to_owned();
        let complaint = [self.error.as_str(), ended.errors.trim()]
            .into_iter()
            .find(|text| !text.is_empty());
        let text = match (ended.code, complaint) {
            (Some(0), _) if !text.is_empty() => Ok(text),
            (_, Some(complaint)) => Err(complaint.into()),
            (None, None) => Err("stopped or timed out".into()),
            (Some(_), None) => Err("empty reply".into()),
        };
        Reply {
            text,
            session: self.session,
        }
    }
}

/// One line for the use of a tool: its name, then what it is used on.
fn step(part: &Value) -> String {
    let given = &part["state"]["input"];
    let detail = DETAILS
        .iter()
        .filter_map(|name| given[name].as_str())
        .find(|detail| !detail.is_empty());
    let first = detail
        .and_then(|detail| detail.lines().next())
        .unwrap_or_default();
    head(
        format!("{} {first}", part["tool"].as_str().unwrap_or("tool")).trim(),
        STEP_WIDTH,
    )
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(lines: &[Value]) -> (Heard, Vec<String>) {
        let (mut heard, mut steps) = (Heard::default(), Vec::new());
        heard.line("not an event", &mut |_| ());
        lines
            .iter()
            .for_each(|line| heard.line(&line.to_string(), &mut |step| steps.push(step)));
        (heard, steps)
    }

    fn ended(code: Option<i32>, errors: &str) -> Ended {
        Ended {
            code,
            errors: errors.into(),
        }
    }

    #[test]
    fn the_answer_is_what_comes_after_the_last_tool() {
        let text =
            |text: &str| json!({ "type": "text", "sessionID": "s1", "part": { "text": text } });
        let tool = json!({ "type": "tool_use", "part": { "tool": "shell", "state": { "input": { "command": "ls\npwd", "path": "x" } } } });
        let (said, steps) = heard(&[text("let me look"), tool, text("one"), text("two")]);
        assert_eq!(steps, ["shell ls"]);
        assert_eq!(
            said.reply(&ended(Some(0), "noise")),
            Reply {
                text: Ok("one\n\ntwo".into()),
                session: Some("s1".into())
            }
        );
    }

    /// What the engine is told for a turn.
    fn told(shell: bool, effort: &str) -> Value {
        let model = Model {
            url: "http://here/v1".into(),
            id: "qwen".into(),
        };
        settings(&Ask {
            prompt: "",
            model: &model,
            effort,
            work: Path::new(""),
            memory: Path::new(""),
            session: None,
            throwaway: false,
            shell,
            timeout: Duration::ZERO,
        })
    }

    #[test]
    fn the_shell_is_taken_away_on_demand() {
        let shell = |has| told(has, "")["permission"].get("bash").cloned();
        assert_eq!((shell(true), shell(false)), (None, Some("deny".into())));
    }

    #[test]
    fn no_hosted_model_is_within_reach() {
        let told = told(true, "");
        let given: Vec<_> = told["provider"].as_object().unwrap().keys().collect();
        assert_eq!(told["enabled_providers"], json!(given));
        assert_eq!(given, ["local"]);
    }

    #[test]
    fn each_turn_has_its_model_and_its_effort() {
        let local = told(true, "low")["provider"]["local"].take();
        assert_eq!(local["options"]["baseURL"], "http://here/v1");
        assert_eq!(local["models"]["model"]["id"], "qwen");
        let options =
            |effort| told(true, effort)["provider"]["local"]["models"]["model"]["options"].take();
        assert_eq!(
            options("low"),
            json!({ "chat_template_kwargs": { "reasoning_effort": "low" } })
        );
        assert_eq!(
            options("off"),
            json!({ "chat_template_kwargs": { "enable_thinking": false } })
        );
        assert_eq!(options(""), json!({}));
    }

    #[test]
    fn a_failure_says_why() {
        let why = |lines: &[Value], ended: Ended| heard(lines).0.reply(&ended).text.unwrap_err();
        let error = json!({ "type": "error", "error": { "name": "Overflow" } });
        assert_eq!(
            why(&[error], ended(Some(1), "trace")),
            r#"{"name":"Overflow"}"#
        );
        assert_eq!(why(&[], ended(Some(1), " trace \n")), "trace");
        assert_eq!(why(&[], ended(None, "")), "stopped or timed out");
        assert_eq!(why(&[], ended(Some(0), "")), "empty reply");
    }

    #[test]
    fn a_tool_without_detail_is_only_named() {
        assert_eq!(step(&json!({ "tool": "todo" })), "todo");
        assert_eq!(
            step(&json!({ "tool": "read", "state": { "input": { "filePath": "/work/a" } } })),
            "read /work/a"
        );
    }
}
