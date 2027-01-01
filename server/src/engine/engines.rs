//! The engines there are. The model that is chosen says which one runs a turn; the rest of Fennec sees only one.

use std::io;
use std::path::Path;
use std::time::Duration;

use fennec_core::context::Part;
use fennec_core::conversation::Usage;
use fennec_engine::session::tokens;

use crate::config::Config;
use crate::engine::agent::Agent;
use crate::engine::claude::session::{self, Kept};
use crate::engine::claude::{self, Claude};
use crate::engine::model::Runner;
use crate::engine::own::Own;
use crate::engine::{Ask, Checked, Engine, Hear, Reply};
use crate::profile::timing;
use crate::stop::Stop;

/// All of them.
#[derive(Debug)]
pub struct Engines {
    /// Ours.
    own: Own,
    /// Claude Code.
    claude: Claude,
}

impl Engines {
    /// Finds what they need on this machine.
    pub fn new(config: &Config) -> io::Result<Self> {
        Ok(Self {
            own: Own::new(config)?,
            claude: Claude::new(config)?,
        })
    }
}

impl Engine for Engines {
    fn ask(&self, ask: &Ask<'_>, hear: &mut Hear, stop: &Stop) -> Reply {
        let _span = timing::span("engine turn");
        let turn = match ask.model.runner {
            Runner::Own => self.own.turn(ask, hear, stop),
            Runner::Claude => self.claude.turn(ask, hear, stop),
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
        let own = session.and_then(session::own);
        let theirs = tokens::total(Kept::beside(memory).folder(), own);
        let ours = tokens::total(memory, session);
        let (Some(ours), Some(theirs)) = (ours, theirs) else {
            return ours.or(theirs);
        };
        Some(Usage {
            input: ours.input + theirs.input,
            output: ours.output + theirs.output,
            context: own.map_or(ours.context, |_| theirs.context),
        })
    }

    fn makeup(&self, memory: &Path, session: &str, length: Option<u64>) -> Option<Vec<Part>> {
        match session::own(session) {
            Some(id) => Kept::beside(memory).makeup(id, length),
            None => self.own.makeup(memory, session, length),
        }
    }

    fn session_length(&self, memory: &Path, session: Option<&str>) -> Option<u64> {
        match session.and_then(session::own) {
            Some(id) => Kept::beside(memory).length(id),
            None => self.own.session_length(memory, session),
        }
    }

    fn agents(&self) -> Vec<Agent> {
        vec![self.claude.agent()]
    }

    fn look_again(&self, agent: &str) {
        if agent == claude::ID {
            self.claude.look_again();
        }
    }

    fn door(&self, agent: &str, comes_in: bool) -> Option<String> {
        (agent == claude::ID).then(|| self.claude.door(comes_in))?
    }
}
