//! The MCP servers: what the user set, the links that are open, and the calls made for the agent.
//!
//! All of it happens here, outside of the sandbox. The agent gives a name and some JSON, and reads what comes back.

mod edit;
mod link;
mod login;

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use fennec_core::mcp::{Loan, Reach, Server, Trouble, lent, of_claude};
use fennec_core::view::mcp::{McpLine, McpView};
use fennec_engine::protocol::Returned;
use serde_json::{Map, Value};
use tokio::runtime::{Builder, Runtime};
use tokio::time::timeout;

use crate::config::Config;
use crate::error::{ApiError, Result};
use crate::kept::Kept;
pub use crate::mcp::edit::Edit;
pub use crate::mcp::link::failed;
use crate::mcp::link::{Link, NEAR};
use crate::mcp::login::{Came, Keeper, Waiting, back};
use crate::stop::Stop;
use crate::store::lock;

/// The servers, and who speaks to them.
pub struct Hub {
    /// What the user set, with what each server said it can do.
    kept: Arc<Kept<Vec<Server>>>,
    /// The settings of Claude Code.
    claude: PathBuf,
    /// The links that are open, by server. One serves every session.
    links: Mutex<HashMap<String, Arc<Link>>>,
    /// What went wrong the last time, by server.
    troubles: Mutex<HashMap<String, Trouble>>,
    /// The logins that were started.
    waiting: Mutex<Vec<Waiting>>,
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
            kept: Arc::new(Kept::open(config.data.join("mcp.json"))?),
            claude: config.home.join(".claude.json"),
            links: Mutex::default(),
            troubles: Mutex::default(),
            waiting: Mutex::default(),
            runtime: Some(runtime),
        })
    }

    /// What the settings screen shows.
    pub fn view(&self) -> McpView {
        let (servers, troubles) = (self.kept.read(), lock(&self.troubles).clone());
        let fine = Trouble::default();
        let trouble = |server: &Server| troubles.get(&server.name).unwrap_or(&fine);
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
        lock(&self.waiting).retain(|one| !asked.contains(&one.name));
        thread::scope(|scope| {
            for name in &asked {
                // What goes wrong is told by the view.
                scope.spawn(|| self.look(name));
            }
        });
        Ok(())
    }

    /// Starts the login of the user to a server, from the page at `origin`. Gives the page to log in on.
    pub fn connect(&self, name: &str, origin: &str) -> Result<String> {
        let back = back(origin)?;
        let (url, client) = self.kept.change(|servers| {
            let server = servers.iter_mut().find(|one| one.name == name);
            let server = server.filter(|one| one.takes_login());
            let Some((server, url)) = server.and_then(|one| match &one.reach {
                Reach::Http { url, .. } => {
                    let url = url.clone();
                    Some((one, url))
                }
                Reach::Command { .. } => None,
            }) else {
                let message = format!("There is no login to do for {name}");
                return Err(ApiError::missing(message));
            };
            // From now on this is how it is opened.
            Ok((url, server.login.get_or_insert_default().clone()))
        })?;
        let keeper = Keeper::new(Arc::clone(&self.kept), name, &url);
        let started = self.within(Waiting::start(keeper, &client, &back));
        let started = started.map_err(|why| {
            let reach = Reach::Http {
                url,
                headers: Default::default(),
            };
            ApiError::new(502, reach.hide(&why))
        })?;
        let page = started.page.clone();
        let mut waiting = lock(&self.waiting);
        waiting.retain(|one| one.name != name);
        waiting.push(started);
        Ok(page)
    }

    /// Ends a login with the address the browser came back to, then asks the server what it can do.
    pub fn finish(&self, address: &str) -> Result<()> {
        let came = Came::read(address)?;
        let started = {
            let mut waiting = lock(&self.waiting);
            let at = waiting.iter().position(|one| one.state == came.state);
            at.map(|at| waiting.swap_remove(at))
        };
        let started = started.ok_or_else(|| {
            ApiError::missing("This login is over, or Fennec was restarted: press Connect again")
        })?;
        self.within(started.finish(&came))
            .map_err(|why| ApiError::new(502, why))?;
        lock(&self.links).remove(&started.name);
        // What goes wrong is told by the view.
        self.look(&started.name).ok();
        Ok(())
    }

    /// Runs something that asks a server for a login, for as long as an answer is worth waiting for.
    fn within<T>(
        &self,
        work: impl Future<Output = std::result::Result<T, String>>,
    ) -> std::result::Result<T, String> {
        let Some(runtime) = &self.runtime else {
            return Err("Fennec is stopping".into());
        };
        let done = runtime.block_on(async { timeout(NEAR, work).await });
        done.unwrap_or_else(|_| Err(format!("no answer after {} seconds", NEAR.as_secs())))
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
        done.unwrap_or_else(|trouble| {
            // What went wrong is for the user: it may tell where the server is.
            lock(&self.links).remove(name);
            let servers = self.kept.read();
            let server = servers.iter().find(|one| one.name == *name);
            let what = if trouble.login {
                "wants the user to log in"
            } else {
                "does not answer"
            };
            if let Some(server) = server {
                let why = server.reach.hide(&trouble.why);
                lock(&self.troubles).insert(name.clone(), Trouble { why, ..trouble });
            }
            failed(format!(
                "{name} {what}. The user finds why in the settings of Fennec."
            ))
        })
    }

    /// Links to a server and learns what it can do. The error is for the user.
    fn look(&self, name: &str) -> std::result::Result<Arc<Link>, Trouble> {
        let servers = self.kept.read();
        let server = servers.iter().find(|one| one.name == name);
        let (Some(server), Some(runtime)) = (server, &self.runtime) else {
            return Err(format!("{name} is not there any more").into());
        };
        let keeper = match &server.reach {
            Reach::Http { url, .. } if server.takes_login() => {
                Some(Keeper::new(Arc::clone(&self.kept), name, url))
            }
            _ => None,
        };
        let opened = Link::open(runtime.handle(), &server.reach, keeper);
        let opened = opened.and_then(|(link, tools)| {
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
            Err(trouble) => {
                let why = server.reach.hide(&trouble.why);
                let trouble = Trouble { why, ..trouble };
                lock(&self.troubles).insert(name.into(), trouble.clone());
                Err(trouble)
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
