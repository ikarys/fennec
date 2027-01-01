//! Claude Code as the engine: the program of the user, unchanged, with the login they gave it themselves. Fennec starts it
//! in the sandbox and speaks with it, and never reads, copies nor sends that login.

mod command;
mod heard;
mod lender;
mod models;
mod results;
pub mod session;
#[cfg(test)]
mod tests;

use std::fs;
use std::io::{self, PipeWriter, Write};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use fennec_core::skill::Skill;
use fennec_core::view::models::Standing;
use fennec_engine::session::tokens;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::config::Config;
use crate::engine::agent::Agent;
use crate::engine::claude::command::{From, GIVEN, PROGRAM};
use crate::engine::claude::heard::Heard;
use crate::engine::claude::models::Models;
use crate::engine::claude::session::Kept;
use crate::engine::sandbox::{Mounts, Sandbox, View};
use crate::engine::{Ask, Hear, Reply, process, rules};
use crate::stop::Stop;
use crate::workspace::skills::{Found, told};

/// What it is known by.
pub const ID: &str = "claude-code";
/// What the user calls it.
pub const NAME: &str = "Claude Code";
/// The file of its login, in its folder. Only whether it is there is ever looked at.
const LOGIN: &str = ".credentials.json";
/// What a turn answers when the program left this machine.
const MISSING: &str = "Claude Code is not installed on this machine any more.";
/// Longest wait for it to say which models it has.
const PATIENCE: Duration = Duration::from_secs(30);

/// Claude Code in its sandbox.
#[derive(Debug)]
pub struct Claude {
    /// Where it runs.
    sandbox: Sandbox,
    /// Folders where the program can be.
    path: Vec<PathBuf>,
    /// The folder of its login, which is Fennec's: the one of the user's own sessions is left alone.
    home: PathBuf,
    /// Its models, as it said them.
    models: Models,
}

impl Claude {
    /// Finds what it needs on this machine. The program itself can come later.
    pub fn new(config: &Config) -> io::Result<Self> {
        let folder = config.data.join("agents");
        let home = folder.join("claude");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&home)?;
        Ok(Self {
            sandbox: Sandbox::new(&config.home)?,
            path: config.path.clone(),
            home,
            models: Models::open(folder.join("claude.json"))?,
        })
    }

    /// Where the program is now: it moves each time it brings itself up to date.
    fn program(&self) -> Option<PathBuf> {
        let mut places = self.path.iter().map(|folder| folder.join("claude"));
        places.find_map(|place| fs::canonicalize(place).ok().filter(|place| place.is_file()))
    }

    /// How it is, and what it offers.
    pub fn agent(&self) -> Agent {
        let program = self.program();
        let standing = match &program {
            None => Standing::Missing,
            Some(_) if !self.home.join(LOGIN).exists() => Standing::LoggedOut,
            Some(_) => Standing::Ready,
        };
        let models = match &program {
            Some(program) if standing == Standing::Ready => {
                self.models.now(program, || self.ask_models(program))
            }
            _ => self.models.left(),
        };
        Agent {
            id: ID,
            name: NAME,
            standing,
            models,
        }
    }

    /// Has its models asked again at the next look.
    pub fn look_again(&self) {
        self.models.forget();
    }

    /// The command that logs the user in or out, in a terminal of theirs: the program does it all by itself.
    pub fn door(&self, comes_in: bool) -> Option<String> {
        let program = quoted(&self.program()?);
        let way = if comes_in { "login" } else { "logout" };
        let home = quoted(&self.home);
        // Without what would have it use another account than the one of this login.
        Some(format!(
            "env -u ANTHROPIC_API_KEY -u ANTHROPIC_AUTH_TOKEN -u CLAUDE_CODE_OAUTH_TOKEN -u CLAUDECODE \
             CLAUDE_CONFIG_DIR={home} {program} auth {way}"
        ))
    }

    /// What it answers when it is only greeted: its models are in it.
    fn ask_models(&self, program: &Path) -> Option<Value> {
        let (work, sessions) = (tempfile::tempdir().ok()?, tempfile::tempdir().ok()?);
        let given = self.given("").ok()?;
        let mut command = self.command(work.path(), sessions.path(), given.path(), program, &[]);
        command.args(command::bare());
        let mut answer = None;
        let (input, mut words) = io::pipe().ok()?;
        writeln!(words, "{}", hello()).ok()?;
        // It leaves once it read that.
        drop(words);
        let mut heard = |line: String| {
            let said: Value = serde_json::from_str(&line).unwrap_or_default();
            if said["type"] == "control_response" {
                answer = Some(said["response"]["response"].clone());
            }
        };
        let (input, stop) = (input.into(), Stop::default());
        process::run_with(&mut command, input, &mut heard, &stop, PATIENCE).ok()?;
        answer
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
            kept: &command::kept(&self.home, sessions),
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
        let kept = Kept::beside(ask.memory);
        fs::create_dir_all(kept.sessions())?;
        let session = ask.session.and_then(session::own);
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
        let (sessions, given) = (kept.sessions(), given.path());
        let mut command = self.command(view.path(), &sessions, given, &program, &shown);
        command.args(command::turn(ask, &from));
        let holds = match from {
            From::Nothing => 0,
            _ => tokens::total(kept.folder(), session).map_or(0, |usage| usage.context),
        };
        let only_sums_up = ask.prompt.is_none();
        let mut heard = Heard::new(kept.folder(), ask.lent, only_sums_up, holds);
        let (input, words) = io::pipe()?;
        let (say, lines) = mpsc::channel();
        let ended = thread::scope(|scope| {
            // Apart: a long message does not fit in the pipe before the program reads it.
            scope.spawn(|| write(words, lines));
            let tell = |line| drop(say.send(line));
            tell(hello());
            tell(said);
            let mut say = Some(say);
            let ended = process::run_with(
                &mut command,
                input.into(),
                &mut |line| {
                    let mut tell = |answer| drop(say.as_ref().map(|say| say.send(answer)));
                    heard.line(&line, hear, &mut tell);
                    if heard.is_over() {
                        say = None;
                    }
                },
                stop,
                ask.timeout,
            );
            // It holds the other end of the pipe: who still writes would wait for ever.
            drop(command);
            ended
        })?;
        if let Some(holds) = heard.window() {
            self.models.learn(&ask.model.id, holds);
        }
        let session = heard.session().map(session::told);
        Ok(heard.reply(&ended, session.or_else(|| ask.session.map(Into::into))))
    }
}

/// Writes lines to the program until nobody has any, or it left.
fn write(mut to: PipeWriter, lines: Receiver<Value>) {
    for line in lines {
        if writeln!(to, "{line}").is_err() {
            return;
        }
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

/// A path as one word of a shell.
fn quoted(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', r"'\''"))
}
