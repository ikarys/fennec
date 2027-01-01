//! Claude Code as the engine: the program of the user, unchanged, with the login they gave it themselves. Fennec starts it
//! in the sandbox and speaks with it, and never reads, copies nor sends that login.

mod command;
mod heard;
mod lender;
mod results;
pub mod session;
#[cfg(test)]
mod tests;

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use fennec_core::skill::Skill;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::config::Config;
use crate::engine::agent::models::One;
use crate::engine::agent::session::{From, blocks};
use crate::engine::agent::talk::talk;
use crate::engine::agent::{Account, Agent, Who, quoted};
use crate::engine::claude::command::{GIVEN, PROGRAM};
use crate::engine::claude::heard::Heard;
use crate::engine::claude::session::WAY;
use crate::engine::model::Runner;
use crate::engine::sandbox::{Mounts, Sandbox, View};
use crate::engine::{Ask, Hear, Reply, rules};
use crate::stop::Stop;
use crate::workspace::skills::{Found, told};

/// Who it is.
pub static WHO: Who = Who {
    id: "claude-code",
    name: "Claude Code",
    runner: Runner::Claude,
    folder: "claude",
    login: ".credentials.json",
};
/// What a turn answers when the program left this machine.
const MISSING: &str = "Claude Code is not installed on this machine any more.";
/// Longest wait for it to say which models it has.
const PATIENCE: Duration = Duration::from_secs(30);
/// The choice of the program itself among its models: each of the others says more.
const DEFAULT: &str = "default";

/// Claude Code in its sandbox.
#[derive(Debug)]
pub struct Claude {
    /// Where it runs.
    sandbox: Sandbox,
    /// Folders where the program can be.
    path: Vec<PathBuf>,
    /// The login of the user.
    account: Account,
}

impl Claude {
    /// Finds what it needs on this machine. The program itself can come later.
    pub fn new(config: &Config) -> io::Result<Self> {
        Ok(Self {
            sandbox: Sandbox::new(&config.home)?,
            path: config.path.clone(),
            account: Account::open(config, &WHO)?,
        })
    }

    /// Where the program is now: it moves each time it brings itself up to date.
    fn program(&self) -> Option<PathBuf> {
        let mut places = self.path.iter().map(|folder| folder.join("claude"));
        places.find_map(|place| fs::canonicalize(place).ok().filter(|place| place.is_file()))
    }

    /// How it is, and what it offers.
    pub fn agent(&self) -> Agent {
        // Its path has its version in it.
        let program = self.program();
        let ask = || self.ask_models(program.as_deref()?);
        self.account.agent(program.as_deref(), ask)
    }

    /// Has its models asked again at the next look.
    pub fn look_again(&self) {
        self.account.models().forget();
    }

    /// The command that logs the user in or out, in a terminal of theirs: the program does it all by itself.
    pub fn door(&self, comes_in: bool) -> Option<String> {
        let program = quoted(&self.program()?);
        let way = if comes_in { "login" } else { "logout" };
        let home = quoted(self.account.home());
        // Without what would have it use another account than the one of this login.
        Some(format!(
            "env -u ANTHROPIC_API_KEY -u ANTHROPIC_AUTH_TOKEN -u CLAUDE_CODE_OAUTH_TOKEN -u CLAUDECODE \
             CLAUDE_CONFIG_DIR={home} {program} auth {way}"
        ))
    }

    /// The models it tells when it is only greeted.
    fn ask_models(&self, program: &Path) -> Option<Vec<One>> {
        let (work, sessions) = (tempfile::tempdir().ok()?, tempfile::tempdir().ok()?);
        let given = self.given("").ok()?;
        let mut command = self.command(work.path(), sessions.path(), given.path(), program, &[]);
        command.args(command::bare());
        let mut models = None;
        let mut hears = |line: &str, _: &mut dyn FnMut(Value)| {
            let said: Value = serde_json::from_str(line).unwrap_or_default();
            if said["type"] == "control_response" {
                models = Some(offered(&said["response"]["response"]));
            }
            models.is_some()
        };
        talk(
            command,
            vec![hello()],
            &mut hears,
            &Stop::default(),
            PATIENCE,
        )
        .ok()?;
        models
    }

    /// Writes what it is given for a turn.
    fn given(&self, rules: &str) -> io::Result<TempDir> {
        let given = tempfile::tempdir()?;
        fs::write(given.path().join(command::RULES), rules)?;
        let wall = given.path().join(command::WALL);
        fs::write(&wall, command::wall(self.sandbox.path()))?;
        fs::set_permissions(&wall, fs::Permissions::from_mode(0o755))?;
        Ok(given)
    }

    /// The program in the sandbox, without its arguments.
    fn command(
        &self,
        work: &Path,
        sessions: &Path,
        given: &Path,
        program: &Path,
        skills: &[(PathBuf, String)],
    ) -> Command {
        let mut shown = vec![
            (program.to_owned(), PROGRAM.to_owned()),
            (given.to_owned(), GIVEN.to_owned()),
        ];
        shown.extend_from_slice(skills);
        let mounts = Mounts {
            kept: &command::kept(self.account.home(), sessions),
            emptied: &command::emptied(),
            shown: &shown,
            sealed: true,
        };
        let mut command = self.sandbox.command(work, mounts);
        command.args(command::program());
        command
    }

    /// Runs one turn, for what can fail before it starts.
    pub fn turn(&self, ask: &Ask<'_>, hear: &mut Hear, stop: &Stop) -> io::Result<Reply> {
        let program = self.program().ok_or_else(|| io::Error::other(MISSING))?;
        let kept = WAY.beside(ask.memory);
        fs::create_dir_all(kept.logs())?;
        let session = ask.session.and_then(|session| WAY.own(session));
        let from = kept.from(session, ask.session_length);
        let Some(said) = said(ask, &from) else {
            // Nothing to sum up: the next turn starts from a short past already.
            return Ok(Reply {
                text: Ok(String::new()),
                session: ask.session.map(Into::into),
            });
        };
        let skills: Vec<Skill> = told(ask.skills);
        let rules = rules::standing(ask.model, &self.sandbox, ask.large, ask.guide, &skills);
        let given = self.given(&rules)?;
        let shown: Vec<(PathBuf, String)> = ask.skills.iter().map(Found::inside).collect();
        let view = View::open(ask.work, ask.throwaway)?;
        let (sessions, given) = (kept.logs(), given.path());
        let mut command = self.command(view.path(), &sessions, given, &program, &shown);
        command.args(command::turn(ask, &from));
        let holds = match from {
            From::Nothing => 0,
            _ => kept.spent(session).map_or(0, |usage| usage.context),
        };
        let only_sums_up = ask.prompt.is_none();
        let mut heard = Heard::new(kept.folder(), ask.lent, only_sums_up, holds);
        let mut hears = |line: &str, say: &mut dyn FnMut(Value)| {
            heard.line(line, hear, say);
            heard.is_over()
        };
        let ended = talk(command, vec![hello(), said], &mut hears, stop, ask.timeout)?;
        if let Some(holds) = heard.window() {
            self.account.models().learn(&ask.model.id, holds);
        }
        let session = heard.session().map(|id| WAY.told(id));
        Ok(heard.reply(&ended, session.or_else(|| ask.session.map(Into::into))))
    }
}

/// What the program is told first. It answers with what it can do.
fn hello() -> Value {
    json!({ "type": "control_request", "request_id": "hello", "request": { "subtype": "initialize" } })
}

/// What a turn says to it. `None` when there is nothing to sum up.
fn said(ask: &Ask<'_>, from: &From) -> Option<Value> {
    let Some(prompt) = ask.prompt else {
        let sum_up = json!({ "role": "user", "content": "/compact" });
        return (*from != From::Nothing).then(|| json!({ "type": "user", "message": sum_up }));
    };
    let past = ask.past.filter(|_| *from == From::Nothing);
    Some(heard::message(&past.map_or_else(
        || prompt.to_owned(),
        |past| format!("{past}\n\n{prompt}"),
    )))
}

/// Reads the models in what the program answers to a greeting.
fn offered(answer: &Value) -> Vec<One> {
    let one = |line: &Value| {
        let id = line["value"].as_str().filter(|id| *id != DEFAULT)?;
        let levels = blocks(&line["supportedEffortLevels"]).filter_map(Value::as_str);
        Some(One {
            id: id.into(),
            label: line["displayName"].as_str().unwrap_or(id).into(),
            levels: levels.map(Into::into).collect(),
            usual: String::new(),
        })
    };
    blocks(&answer["models"]).filter_map(one).collect()
}
