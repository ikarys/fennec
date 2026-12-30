//! The MCP servers: what the user set, the links that are open, and the calls made for the agent.
//!
//! All of it happens here, outside of the sandbox. The agent gives a name and some JSON, and reads what comes back.

mod edit;
mod link;

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use fennec_core::mcp::{Loan, Server, lent, of_claude};
use fennec_core::view::mcp::{McpLine, McpView};
use fennec_engine::protocol::Returned;
use serde_json::{Map, Value};
use tokio::runtime::{Builder, Runtime};

use crate::config::Config;
use crate::error::Result;
use crate::kept::Kept;
pub use crate::mcp::edit::Edit;
use crate::mcp::link::{Link, failed};
use crate::stop::Stop;
use crate::store::lock;

/// The servers, and who speaks to them.
pub struct Hub {
    /// What the user set, with what each server said it can do.
    kept: Kept<Vec<Server>>,
    /// The settings of Claude Code.
    claude: PathBuf,
    /// The links that are open, by server. One serves every session.
    links: Mutex<HashMap<String, Arc<Link>>>,
    /// What went wrong the last time, by server.
    troubles: Mutex<HashMap<String, String>>,
    /// Runs the links. `None` only while it is dropped.
    runtime: Option<Runtime>,
}

impl Hub {
    /// Reads what the user set. No server is spoken to before it is needed.
    pub fn open(config: &Config) -> io::Result<Self> {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("mcp")
            .enable_all()
            .build()?;
        Ok(Self {
            kept: Kept::open(config.data.join("mcp.json"))?,
            claude: config.home.join(".claude.json"),
            links: Mutex::default(),
            troubles: Mutex::default(),
            runtime: Some(runtime),
        })
    }

    /// What the settings screen shows.
    pub fn view(&self) -> McpView {
        let (servers, troubles) = (self.kept.read(), lock(&self.troubles).clone());
        let trouble = |server: &Server| troubles.get(&server.name).map_or("", String::as_str);
        McpView {
            found: self
                .found(&servers)
                .into_iter()
                .map(|one| one.name)
                .collect(),
            servers: servers
                .iter()
                .map(|server| McpLine::of(server, trouble(server)))
                .collect(),
        }
    }

    /// Makes a change, then asks the servers it brings what they can do.
    pub fn edit(&self, edit: Edit) -> Result<()> {
        let found = match edit {
            Edit::Import => self.found(&self.kept.read()),
            _ => Vec::new(),
        };
        let asked = self.kept.change(|servers| edit.make(servers, found))?;
        // Closed first: what was set may not be what is running.
        lock(&self.links).retain(|name, _| !asked.contains(name) && self.is_on(name));
        thread::scope(|scope| {
            for name in &asked {
                // What goes wrong is told by the view.
                scope.spawn(|| self.look(name));
            }
        });
        Ok(())
    }

    /// The tools lent for a turn. Without `acts`, only the ones that say they change nothing.
    pub fn lend(&self, acts: bool) -> Vec<Loan> {
        lent(&self.kept.read(), acts)
    }

    /// Uses one of the tools lent for a turn. Any other name is refused: the engine is in the sandbox, with what the
    /// agent runs, and is not trusted.
    pub fn call(
        &self,
        loans: &[Loan],
        tool: &str,
        args: Map<String, Value>,
        stop: &Stop,
    ) -> Returned {
        let Some(loan) = loans.iter().find(|loan| loan.lent.name == tool) else {
            return failed(format!("There is no tool named {tool}."));
        };
        let name = &loan.server;
        let open = lock(&self.links).get(name).cloned();
        let link = match open.filter(|link| !link.is_closed()) {
            Some(link) => Ok(link),
            None => self.look(name),
        };
        let done = link.and_then(|link| link.call(&loan.tool, args, stop));
        done.unwrap_or_else(|why| {
            // What went wrong is for the user: it may tell where the server is.
            lock(&self.links).remove(name);
            let servers = self.kept.read();
            let server = servers.iter().find(|one| one.name == *name);
            let why = server.map_or_else(String::new, |server| server.reach.hide(&why));
            lock(&self.troubles).insert(name.clone(), why);
            failed(format!(
                "{name} does not answer. The user finds why in the settings of Fennec."
            ))
        })
    }

    /// Links to a server and learns what it can do. The error is for the user.
    fn look(&self, name: &str) -> std::result::Result<Arc<Link>, String> {
        let servers = self.kept.read();
        let server = servers.iter().find(|one| one.name == name);
        let (Some(server), Some(runtime)) = (server, &self.runtime) else {
            return Err(format!("{name} is not there any more"));
        };
        let opened = Link::open(runtime.handle(), &server.reach).and_then(|(link, tools)| {
            let learn = |servers: &mut Vec<Server>| {
                // Taken away or changed meanwhile: this link is of no use.
                let same = |one: &&mut Server| one.name == name && one.reach == server.reach;
                let now = servers.iter_mut().find(same);
                if let Some(now) = now {
                    now.tools = tools;
                }
                Ok(())
            };
            self.kept.change(learn).map_err(|error| error.message)?;
            Ok(Arc::new(link))
        });
        match opened {
            Ok(link) => {
                lock(&self.troubles).remove(name);
                lock(&self.links).insert(name.into(), Arc::clone(&link));
                Ok(link)
            }
            Err(why) => {
                let why = server.reach.hide(&why);
                lock(&self.troubles).insert(name.into(), why.clone());
                Err(why)
            }
        }
    }

    /// Whether a server is there and on.
    fn is_on(&self, name: &str) -> bool {
        let servers = self.kept.read();
        servers.iter().any(|one| one.on && one.name == name)
    }

    /// The servers of Claude Code that are not here.
    fn found(&self, servers: &[Server]) -> Vec<Server> {
        let settings = std::fs::read_to_string(&self.claude).unwrap_or_default();
        let mut found = of_claude(&settings);
        found.retain(|one| servers.iter().all(|server| server.name != one.name));
        found
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        lock(&self.links).clear();
        if let Some(runtime) = self.runtime.take() {
            // Waiting for it is not allowed where a server may be dropped.
            runtime.shutdown_background();
        }
    }
}
