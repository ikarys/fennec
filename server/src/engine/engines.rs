//! The engines there are. The model that is chosen says which one runs a turn; the rest of Fennec sees only one.

use std::io;
use std::path::Path;
use std::time::Duration;

use fennec_core::context::Part;
use fennec_core::conversation::Usage;
use fennec_engine::session::tokens;

use crate::config::Config;
use crate::engine::agent::Agent;
use crate::engine::agent::session::{Kept, Way};
use crate::engine::claude::{self, Claude};
use crate::engine::codex::{self, Codex};
use crate::engine::model::Runner;
use crate::engine::own::Own;
use crate::engine::{Ask, Checked, Engine, Hear, Reply};
use crate::profile::timing;
use crate::stop::Stop;

/// How the ones that are programs of their own keep their sessions.
pub static WAYS: [&Way; 2] = [&claude::session::WAY, &codex::session::WAY];

/// All of them.
#[derive(Debug)]
pub struct Engines {
    /// Ours.
    own: Own,
    /// Claude Code.
    claude: Claude,
    /// Codex.
    codex: Codex,
}

impl Engines {
    /// Finds what they need on this machine.
    pub fn new(config: &Config) -> io::Result<Self> {
        Ok(Self {
            own: Own::new(config)?,
            claude: Claude::new(config)?,
            codex: Codex::new(config)?,
        })
    }
}

impl Engine for Engines {
    fn ask(&self, ask: &Ask<'_>, hear: &mut Hear, stop: &Stop) -> Reply {
        let _span = timing::span("engine turn");
        let turn = match ask.model.runner {
            Runner::Own => self.own.turn(ask, hear, stop),
            Runner::Claude => self.claude.turn(ask, hear, stop),
            Runner::Codex => self.codex.turn(ask, hear, stop),
        };
        turn.unwrap_or_else(|error| Reply {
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
        self.own.check(command, work, stop, timeout)
    }

    fn serve(
        &self,
        work: &Path,
        port: u16,
        on_line: &mut dyn FnMut(String),
        stop: &Stop,
    ) -> io::Result<()> {
        self.own.serve(work, port, on_line, stop)
    }

    /// A conversation can have been with several: what it cost is all of it, what it holds is what its session does.
    fn usage(&self, memory: &Path, session: Option<&str>) -> Option<Usage> {
        let own = session.and_then(|session| theirs(memory, session));
        let all = WAYS.iter().filter_map(|way| way.beside(memory).spent(None));
        let all = tokens::total(memory, session).into_iter().chain(all);
        let sum = |sum: Usage, one: Usage| Usage {
            input: sum.input + one.input,
            output: sum.output + one.output,
            told: sum.told + one.told,
            reused: sum.reused + one.reused,
            ..sum
        };
        let usage = all.reduce(sum)?;
        let held = own.and_then(|(kept, id)| kept.spent(Some(id)));
        Some(Usage {
            context: held.map_or(usage.context, |held| held.context),
            ..usage
        })
    }

    fn makeup(&self, memory: &Path, session: &str, length: Option<u64>) -> Option<Vec<Part>> {
        match theirs(memory, session) {
            Some((kept, id)) => kept.makeup(id, length),
            None => self.own.makeup(memory, session, length),
        }
    }

    fn session_length(&self, memory: &Path, session: Option<&str>) -> Option<u64> {
        match session.and_then(|session| theirs(memory, session)) {
            Some((kept, id)) => kept.length(id),
            None => self.own.session_length(memory, session),
        }
    }

    fn agents(&self) -> Vec<Agent> {
        vec![self.claude.agent(), self.codex.agent()]
    }

    fn look_again(&self, agent: &str) {
        if agent == claude::WHO.id {
            self.claude.look_again();
        } else if agent == codex::WHO.id {
            self.codex.look_again();
        }
    }

    fn door(&self, agent: &str, comes_in: bool) -> Option<String> {
        if agent == claude::WHO.id {
            self.claude.door(comes_in)
        } else if agent == codex::WHO.id {
            self.codex.door(comes_in)
        } else {
            None
        }
    }
}

/// Where a session is kept when it is one of another program, and its name there.
fn theirs<'a>(memory: &Path, session: &'a str) -> Option<(Kept, &'a str)> {
    WAYS.iter()
        .find_map(|way| Some((way.beside(memory), way.own(session)?)))
}
