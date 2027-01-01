//! Our own engine: this very program, started in the sandbox for one turn.

use std::io::{self, PipeWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use fennec_core::context::Part;
use fennec_core::conversation::Usage;
use fennec_core::skill::Skill;
use fennec_engine::protocol::{Painter, Report, Request, Served, Work};
use fennec_engine::session::{self, makeup, tokens};
use serde_json::{Value, json};

use crate::config::Config;
use crate::engine::model;
use crate::engine::process::{self, Ended};
use crate::engine::sandbox::{GIVEN, MEMORY, Mounts, Sandbox, View, WORK};
use crate::engine::{Ask, Checked, Engine, Hear, Reply, commands, rules};
use crate::models::efforts;
use crate::profile::timing;
use crate::stop::Stop;
use crate::workspace::skills::Found;

/// The word that starts the engine instead of Fennec.
pub const COMMAND: &str = "engine";
/// Where this program is, in the sandbox.
const PROGRAM: &str = "/opt/fennec/fennec";
/// The file of the request, among what is given.
const REQUEST: &str = "request.json";

/// Our engine in its sandbox.
#[derive(Debug)]
pub struct Own {
    /// Where it runs.
    sandbox: Sandbox,
}

impl Own {
    /// Finds what it needs on this machine.
    pub fn new(config: &Config) -> io::Result<Self> {
        let mut sandbox = Sandbox::new(&config.home)?;
        sandbox.show(&keep_program(&config.data)?, PROGRAM);
        Ok(Self { sandbox })
    }

    /// Runs one turn, for what can fail before it starts.
    fn turn(&self, ask: &Ask<'_>, hear: &mut Hear, stop: &Stop) -> io::Result<Reply> {
        std::fs::create_dir_all(ask.memory)?;
        let skills: Vec<Skill> = told(ask.skills);
        let rules = rules::standing(ask.model, &self.sandbox, ask.large, ask.guide, &skills);
        let shown: Vec<(PathBuf, String)> = ask.skills.iter().map(Found::inside).collect();
        let request = request(ask, rules);
        let given = tempfile::tempdir()?;
        std::fs::write(given.path().join(REQUEST), serde_json::to_vec(&request)?)?;
        let view = View::open(ask.work, ask.throwaway)?;
        let mut command = self.sandbox.command(
            view.path(),
            Mounts {
                kept: &[
                    (ask.memory.into(), MEMORY.into()),
                    (given.path().into(), GIVEN.into()),
                ],
                shown: &shown,
                ..Mounts::default()
            },
        );
        command.args([PROGRAM, COMMAND, &format!("{GIVEN}/{REQUEST}")]);
        let mut heard = Heard {
            session: ask.session.map(Into::into),
            end: None,
        };
        let (input, mut words) = io::pipe()?;
        let ended = process::run_with(
            &mut command,
            input.into(),
            &mut |line| {
                if let Some(answer) = heard.line(&line, hear) {
                    tell(&mut words, answer);
                }
            },
            stop,
            ask.timeout,
        )?;
        Ok(heard.reply(&ended))
    }
}

/// Answers the engine, on a line of its input. One that left is about to be seen as ended.
fn tell(words: &mut PipeWriter, answer: Option<Value>) {
    let _ = writeln!(words, "{}", json!(answer));
}

/// Puts this program aside, so that the engine stays the one of this server when it is built again meanwhile.
fn keep_program(data: &Path) -> io::Result<PathBuf> {
    let (kept, new) = (data.join("program"), data.join("program.new"));
    std::fs::create_dir_all(data)?;
    std::fs::copy(std::env::current_exe()?, &new)?;
    // In one move: a turn left by another server may still run the last one.
    std::fs::rename(&new, &kept)?;
    Ok(kept)
}

impl Engine for Own {
    fn ask(&self, ask: &Ask<'_>, hear: &mut Hear, stop: &Stop) -> Reply {
        let _span = timing::span("engine turn");
        self.turn(ask, hear, stop).unwrap_or_else(|error| Reply {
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
        commands::check(&self.sandbox, command, work, stop, timeout)
    }

    fn serve(
        &self,
        work: &Path,
        port: u16,
        on_line: &mut dyn FnMut(String),
        stop: &Stop,
    ) -> io::Result<()> {
        commands::serve(&self.sandbox, work, port, on_line, stop)
    }

    fn usage(&self, memory: &Path, session: Option<&str>) -> Option<Usage> {
        tokens::total(memory, session)
    }

    fn makeup(&self, memory: &Path, session: &str, length: Option<u64>) -> Option<Vec<Part>> {
        makeup::makeup(memory, session, length)
    }

    fn session_length(&self, memory: &Path, session: Option<&str>) -> Option<u64> {
        session::length(memory, session)
    }
}

/// The skills the agent is told of.
fn told(skills: &[Found]) -> Vec<Skill> {
    let on = skills.iter().filter(|found| found.on);
    on.map(|found| found.skill.clone()).collect()
}

/// The request of a turn, as the engine sees things from the sandbox.
fn request(ask: &Ask<'_>, rules: String) -> Request {
    Request {
        prompt: ask.prompt.map(Into::into),
        rules,
        model: Served {
            url: ask.model.door().into(),
            id: ask.model.id.clone(),
            context: ask.context.unwrap_or(model::CONTEXT),
            sees: ask.model.sees(),
            settings: efforts::in_request(ask.effort, ask.model.away),
        },
        painter: ask.painter.map(|model| Painter {
            url: model.door().into(),
            id: model.id.clone(),
        }),
        session: ask.session.map(Into::into),
        session_length: ask.session_length,
        past: ask.past.map(Into::into),
        shell: ask.shell,
        lent: ask.lent.to_vec(),
        work: WORK.into(),
        memory: MEMORY.into(),
    }
}

/// What the engine said so far.
#[derive(Debug, Default)]
struct Heard {
    /// Its session.
    session: Option<String>,
    /// How the turn ended.
    end: Option<Result<String, String>>,
}

impl Heard {
    /// Reads one report. A line that is not one is ignored. Gives what to answer, for the ones that wait for it.
    fn line(&mut self, line: &str, hear: &mut Hear) -> Option<Option<Value>> {
        match serde_json::from_str(line) {
            Ok(Report::Session { id }) => self.session = Some(id),
            Ok(Report::Spent { on, ms }) => timing::record(kind(on), Duration::from_millis(ms)),
            Ok(Report::Answer { text }) => self.end = Some(Ok(text)),
            Ok(Report::Failed { why }) => self.end = Some(Err(why)),
            Ok(report @ (Report::Between | Report::Call { .. })) => return Some(hear(report)),
            Ok(report) => drop(hear(report)),
            Err(_) => {}
        }
        None
    }

    /// The answer, once the engine ended.
    fn reply(self, ended: &Ended) -> Reply {
        let without = || {
            Err(match (ended.code, ended.errors.trim()) {
                (None, _) => "stopped or timed out".into(),
                (_, "") => "the engine stopped without an answer".into(),
                (_, errors) => errors.into(),
            })
        };
        Reply {
            text: self.end.unwrap_or_else(without),
            session: self.session,
        }
    }
}

/// What the time of a kind of work is shown under.
fn kind(on: Work) -> &'static str {
    match on {
        Work::Model => "model answer",
        Work::Tool => "tool",
        Work::Compaction => "compaction",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::Model;

    fn heard(reports: &[Report], code: Option<i32>, errors: &str) -> (Reply, Vec<Report>) {
        let (mut heard, mut told) = (Heard::default(), Vec::new());
        assert_eq!(heard.line("not a report", &mut |_| None), None);
        for report in reports {
            let line = serde_json::to_string(report).unwrap();
            let answer = heard.line(&line, &mut |report| {
                told.push(report);
                Some(json!("in blue"))
            });
            let waits = matches!(report, Report::Between | Report::Call { .. });
            assert_eq!(answer, waits.then(|| Some(json!("in blue"))));
        }
        let ended = Ended {
            code,
            errors: errors.into(),
        };
        (heard.reply(&ended), told)
    }

    #[test]
    fn the_program_is_kept_and_replaced_at_each_start() {
        let data = tempfile::tempdir().unwrap();
        let first = keep_program(&data.path().join("new")).unwrap();
        std::fs::write(&first, "old").unwrap();
        let kept = keep_program(&data.path().join("new")).unwrap();
        let size = |path: &Path| std::fs::metadata(path).unwrap().len();
        assert_eq!(size(&kept), size(&std::env::current_exe().unwrap()));
    }

    #[test]
    fn the_reports_make_the_reply() {
        let reports = [
            Report::Session { id: "s-1".into() },
            Report::Step {
                text: "read a".into(),
            },
            Report::Spent {
                on: Work::Compaction,
                ms: 3,
            },
            Report::Between,
            Report::Call {
                tool: "box__look".into(),
                args: serde_json::Map::new(),
            },
            Report::Answer { text: "ok".into() },
        ];
        let (reply, told) = heard(&reports, Some(0), "");
        assert_eq!(
            told,
            [reports[1].clone(), Report::Between, reports[4].clone()],
            "the rest is not for the page"
        );
        assert_eq!(
            (reply.text, reply.session.as_deref()),
            (Ok("ok".into()), Some("s-1"))
        );
        let measured = timing::all();
        assert!(measured.iter().any(|timing| timing.name == "compaction"));
    }

    #[test]
    fn a_turn_without_an_answer_says_why() {
        let why =
            |reports: &[Report], code, errors| heard(reports, code, errors).0.text.unwrap_err();
        let failed = Report::Failed {
            why: "no model".into(),
        };
        assert_eq!(why(&[failed], Some(0), "noise"), "no model");
        assert_eq!(why(&[], None, "noise"), "stopped or timed out");
        assert_eq!(why(&[], Some(1), " trace\n"), "trace");
        assert!(why(&[], Some(0), "").contains("without an answer"));
    }

    #[test]
    fn a_request_holds_what_was_asked_as_seen_from_the_sandbox() {
        let model = Model {
            url: "http://127.0.0.1:9/v1".into(),
            id: "qwen".into(),
            ..Model::default()
        };
        let ask = Ask {
            prompt: Some("hi"),
            model: &model,
            effort: "low",
            context: Some(9),
            painter: Some(&model),
            work: Path::new("/home/me/copy"),
            memory: Path::new("/home/me/engine"),
            session: Some("s-1"),
            session_length: Some(7),
            past: Some("before"),
            large: &[],
            guide: None,
            skills: &[],
            lent: &[],
            throwaway: false,
            shell: false,
            timeout: Duration::ZERO,
        };
        let request = request(&ask, "rules".into());
        assert_eq!(request.painter.unwrap().id, "qwen");
        assert_eq!(request.model.context, 9);
        assert_eq!(request.past.as_deref(), Some("before"));
        assert_eq!(request.session_length, Some(7));
        assert_eq!(
            (request.prompt.as_deref(), request.shell),
            (Some("hi"), false)
        );
        assert_eq!((request.work, request.memory), (WORK.into(), MEMORY.into()));
        assert_eq!(
            request.model.settings,
            json!({ "chat_template_kwargs": { "reasoning_effort": "low" } })
        );
    }

    #[test]
    fn a_link_left_in_the_memory_leads_nowhere() {
        let home = tempfile::tempdir().unwrap();
        let (memory, work) = (home.path().join("engine"), home.path().join("work"));
        std::fs::create_dir_all(&memory).unwrap();
        std::fs::create_dir_all(&work).unwrap();
        let precious = home.path().join("precious");
        std::fs::write(&precious, "mine").unwrap();
        std::os::unix::fs::symlink(&precious, memory.join(REQUEST)).unwrap();
        let model = Model::default();
        let engine = Own {
            sandbox: Sandbox::new(home.path()).unwrap(),
        };
        let ask = Ask {
            prompt: Some("hi"),
            model: &model,
            effort: "",
            context: None,
            painter: None,
            work: &work,
            memory: &memory,
            session: None,
            session_length: None,
            past: None,
            large: &[],
            guide: None,
            skills: &[],
            lent: &[],
            throwaway: false,
            shell: true,
            timeout: Duration::from_secs(20),
        };
        // There is no model and no answer, but the turn did start.
        assert!(
            engine
                .ask(&ask, &mut |_| None, &Stop::default())
                .text
                .is_err()
        );
        assert_eq!(std::fs::read_to_string(precious).unwrap(), "mine");
    }
}
