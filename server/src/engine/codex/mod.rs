//! Codex as the engine: the program of the user, unchanged, with the login they gave it themselves. Fennec starts it in
//! the sandbox and speaks with it, and never reads, copies nor sends that login.

mod command;
mod heard;
mod results;
pub mod session;
#[cfg(test)]
mod tests;
mod wire;

use std::env::consts::ARCH;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use fennec_core::skill::Skill;
use serde_json::Value;
use tempfile::TempDir;

use crate::config::Config;
use crate::engine::agent::models::One;
use crate::engine::agent::session::{From, blocks};
use crate::engine::agent::talk::talk;
use crate::engine::agent::{Account, Agent, Who, quoted};
use crate::engine::codex::command::{GIVEN, PROGRAM, SETTINGS};
use crate::engine::codex::heard::{Asked, Heard, SHUT};
use crate::engine::codex::session::WAY;
use crate::engine::model::Runner;
use crate::engine::sandbox::{Mounts, Sandbox, View};
use crate::engine::{Ask, Hear, Reply, rules};
use crate::stop::Stop;
use crate::workspace::skills::{Found, told};

/// Who it is.
pub static WHO: Who = Who {
    id: "codex",
    name: "Codex",
    runner: Runner::Codex,
    folder: "codex",
    login: "auth.json",
};
/// What a turn answers when the program left this machine.
const MISSING: &str = "Codex is not installed on this machine any more.";
/// What a turn without commands answers. Codex has no other way to read a file.
const NO_SHELL: &str = "Codex only works with commands, and this agent may not run any: give it \
                        another model, or let it run commands.";
/// Longest wait for it to say which models it has.
const PATIENCE: Duration = Duration::from_secs(30);
/// What says which version it is, at the root of what is installed.
const ABOUT: &str = "codex-package.json";

/// Codex in its sandbox.
#[derive(Debug)]
pub struct Codex {
    /// Where it runs.
    sandbox: Sandbox,
    /// Folders where the program can be.
    path: Vec<PathBuf>,
    /// The login of the user.
    account: Account,
}

impl Codex {
    /// Finds what it needs on this machine. The program itself can come later.
    pub fn new(config: &Config) -> io::Result<Self> {
        Ok(Self {
            sandbox: Sandbox::new(&config.home)?,
            path: config.path.clone(),
            account: Account::open(config, &WHO)?,
        })
    }

    /// The folder of the program and of the ones it comes with, wherever it was installed from.
    fn program(&self) -> Option<PathBuf> {
        let places = self.path.iter().map(|folder| folder.join("codex"));
        places.filter_map(|place| installed(&place)).next()
    }

    /// How it is, and what it offers.
    pub fn agent(&self) -> Agent {
        let program = self.program();
        // Its folder can stay the same from a version to the next.
        let version = program.as_deref().map(|root| root.join(version(root)));
        let ask = || self.ask_models(program.as_deref()?);
        self.account.agent(version.as_deref(), ask)
    }

    /// Has its models asked again at the next look.
    pub fn look_again(&self) {
        self.account.models().forget();
    }

    /// The command that logs the user in or out, in a terminal of theirs: the program does it all by itself.
    pub fn door(&self, comes_in: bool) -> Option<String> {
        let program = quoted(&self.program()?.join("bin/codex"));
        let way = if comes_in { "login" } else { "logout" };
        let home = quoted(self.account.home());
        // Without what would have it use another account than the one of this login, and in a file: a keyring of the
        // system cannot be reached from the sandbox.
        Some(format!(
            "env -u OPENAI_API_KEY -u CODEX_API_KEY -u CODEX_ACCESS_TOKEN CODEX_HOME={home} {program} \
             -c cli_auth_credentials_store='\"file\"' {way}"
        ))
    }

    /// The models it tells when it is asked.
    fn ask_models(&self, program: &Path) -> Option<Vec<One>> {
        let (work, sessions) = (tempfile::tempdir().ok()?, tempfile::tempdir().ok()?);
        let given = self.given().ok()?;
        let command = self.command(work.path(), sessions.path(), given.path(), program, &[]);
        let mut models = None;
        let mut hears = |line: &str, say: &mut dyn FnMut(Value)| {
            let said: Value = serde_json::from_str(line).unwrap_or_default();
            if said["id"] == wire::HELLO && said["method"].is_null() {
                say(wire::greeted());
                say(wire::models());
            } else if said["id"] == wire::OPEN && said["method"].is_null() {
                models = Some(offered(&said["result"]));
            }
            models.is_some()
        };
        let first = vec![wire::hello()];
        talk(command, first, &mut hears, &Stop::default(), PATIENCE).ok()?;
        models
    }

    /// Writes what it is given for a turn.
    fn given(&self) -> io::Result<TempDir> {
        let given = tempfile::tempdir()?;
        let settings = command::settings(self.sandbox.path());
        fs::write(given.path().join(SETTINGS), settings)?;
        Ok(given)
    }

    /// The program in the sandbox.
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
            (
                given.join(SETTINGS),
                format!("{}/{SETTINGS}", command::HOME),
            ),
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
        if !ask.shell {
            return Err(io::Error::other(NO_SHELL));
        }
        if !self.account.is_open() {
            return Err(io::Error::other(SHUT));
        }
        let kept = WAY.beside(ask.memory);
        fs::create_dir_all(kept.logs())?;
        let session = ask.session.and_then(|session| WAY.own(session));
        // A session keeps the tools it was started with: one that lacks some starts again, from what was said.
        let fits = |id: &&str| ask.prompt.is_none() || session::has(&kept, id, ask.lent);
        let from = kept.from(session.filter(fits), ask.session_length);
        let prompt = match ask.prompt {
            // Nothing to sum up: the next turn starts from a short past already.
            None if from == From::Nothing => {
                return Ok(Reply {
                    text: Ok(String::new()),
                    session: ask.session.map(Into::into),
                });
            }
            None => None,
            Some(prompt) => {
                let past = ask.past.filter(|_| from == From::Nothing);
                Some(past.map_or_else(|| prompt.to_owned(), |past| format!("{past}\n\n{prompt}")))
            }
        };
        let skills: Vec<Skill> = told(ask.skills);
        let rules = rules::standing(ask.model, &self.sandbox, ask.large, ask.guide, &skills);
        let given = self.given()?;
        let shown: Vec<(PathBuf, String)> = ask.skills.iter().map(Found::inside).collect();
        let view = View::open(ask.work, ask.throwaway)?;
        let command = self.command(view.path(), &kept.logs(), given.path(), &program, &shown);
        let holds = match from {
            From::Nothing => 0,
            _ => kept.spent(session).map_or(0, |usage| usage.context),
        };
        let asked = Asked {
            open: wire::open(ask, &rules, &from),
            prompt,
            effort: ask.effort,
            lent: ask.lent,
            holds,
        };
        let mut heard = Heard::new(kept.folder(), asked);
        let mut hears = |line: &str, say: &mut dyn FnMut(Value)| {
            heard.line(line, hear, say);
            heard.is_over()
        };
        let first = vec![wire::hello()];
        let ended = talk(command, first, &mut hears, stop, ask.timeout)?;
        if let Some(holds) = heard.window() {
            self.account.models().learn(&ask.model.id, holds);
        }
        let session = heard.session().map(|id| WAY.told(id));
        Ok(heard.reply(&ended, session.or_else(|| ask.session.map(Into::into))))
    }
}

/// The folder of the program behind the `codex` of a folder of programs: npm puts a script there, which starts the one
/// made for this machine. That one is taken, so that nothing else has to be in the sandbox.
fn installed(place: &Path) -> Option<PathBuf> {
    let place = fs::canonicalize(place).ok()?;
    let package = place.parent()?.parent()?;
    let (short, long) = match ARCH {
        "aarch64" => ("arm64", "aarch64"),
        _ => ("x64", "x86_64"),
    };
    let apart = format!("codex-linux-{short}");
    let vendor = format!("vendor/{long}-unknown-linux-musl");
    let roots = [
        package.to_owned(),
        package
            .join("node_modules/@openai")
            .join(&apart)
            .join(&vendor),
        package.with_file_name(&apart).join(&vendor),
        package.join(&vendor),
    ];
    let is_whole = |root: &PathBuf| root.join(ABOUT).is_file() && root.join("bin/codex").is_file();
    roots.into_iter().find(is_whole)
}

/// The version that is installed, "" when it does not say.
fn version(program: &Path) -> String {
    let about = fs::read(program.join(ABOUT)).unwrap_or_default();
    let about: Value = serde_json::from_slice(&about).unwrap_or_default();
    about["version"].as_str().unwrap_or_default().to_owned()
}

/// Reads the models in its answer.
fn offered(answer: &Value) -> Vec<One> {
    let one = |line: &Value| {
        let id = line["model"].as_str().filter(|_| line["hidden"] != true)?;
        let levels = blocks(&line["supportedReasoningEfforts"]);
        let levels = levels.filter_map(|level| level["reasoningEffort"].as_str());
        Some(One {
            id: id.into(),
            label: line["displayName"].as_str().unwrap_or(id).into(),
            levels: levels.map(Into::into).collect(),
            usual: line["defaultReasoningEffort"]
                .as_str()
                .unwrap_or_default()
                .into(),
        })
    };
    blocks(&answer["data"]).filter_map(one).collect()
}
