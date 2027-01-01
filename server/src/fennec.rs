//! Everything a request or a work needs, in one place.

use std::collections::BTreeSet;
use std::io;
use std::sync::Arc;

use fennec_core::factory::backlog::Backlog;
use fennec_core::factory::team::Team;
use fennec_core::library::Library;
use fennec_core::memory::Memory;
use fennec_core::servers::Servers;
use fennec_core::spent::Totals;

use crate::config::Config;
use crate::engine::Engine;
use crate::flow::wake::Idle;
use crate::flow::worker::Places;
use crate::http;
use crate::kept::Kept;
use crate::key::Key;
use crate::live::Lives;
use crate::machine::Machine;
use crate::mcp::Hub;
use crate::models::shelf::Shelf;
use crate::preview::app::Apps;
use crate::profile::sampler::Sampler;
use crate::review::turns::Turns;
use crate::store::Store;
use crate::totals;

/// The running program.
pub struct Fennec {
    /// Its settings.
    pub config: Config,
    /// What the user's browser proves itself with.
    pub key: Key,
    /// The conversations.
    pub store: Store,
    /// How they are arranged.
    pub library: Kept<Library>,
    /// The team of the factory.
    pub factory: Kept<Team>,
    /// What the user wants done.
    pub tasks: Kept<Backlog>,
    /// The names of the skills the agent is not told of.
    pub silenced: Kept<BTreeSet<String>>,
    /// What they keep from one session to the next.
    pub memory: Kept<Memory>,
    /// How to start the servers of their projects.
    pub servers: Kept<Servers>,
    /// What each project took, whatever became of its sessions.
    pub totals: Kept<Totals>,
    /// The folders where files go without asking.
    pub trusted: Kept<BTreeSet<String>>,
    /// The models it can use.
    pub models: Shelf,
    /// What sends the requests of the agent to the models that have a key.
    pub relayed: reqwest::Client,
    /// The programs it can ask on behalf of the agent.
    pub mcp: Hub,
    /// What does the work.
    pub engine: Arc<dyn Engine>,
    /// The works under way.
    pub places: Places,
    /// Who puts files in the folders of the user.
    pub turns: Turns,
    /// The app being shown.
    pub apps: Apps,
    /// What the agents do now.
    pub lives: Lives,
    /// What the agents ask to run on the machine, and the terminals of the user.
    pub machine: Machine,
    /// How long the model has not been used.
    pub idle: Idle,
    /// What it costs.
    pub profile: Sampler,
}

impl Fennec {
    /// Opens the data folder. Nothing runs yet.
    pub fn open(config: Config, engine: Arc<dyn Engine>) -> io::Result<Arc<Self>> {
        let app = Self {
            store: Store::open(config.data.clone())?,
            key: Key::open(&config.data.join("key"))?,
            library: Kept::open(config.data.join("library.json"))?,
            factory: Kept::open(config.data.join("factory.json"))?,
            tasks: Kept::open(config.data.join("tasks.json"))?,
            silenced: Kept::open(config.data.join("skills.json"))?,
            memory: Kept::open(config.data.join("memory.json"))?,
            servers: Kept::open(config.data.join("servers.json"))?,
            totals: Kept::open(config.data.join("totals.json"))?,
            trusted: Kept::open(config.data.join("trusted.json"))?,
            models: Shelf::open(&config, Arc::clone(&engine))?,
            relayed: http::relay::client().map_err(io::Error::other)?,
            mcp: Hub::open(&config)?,
            config,
            engine,
            places: Places::default(),
            turns: Turns::default(),
            apps: Apps::default(),
            lives: Lives::default(),
            machine: Machine::default(),
            idle: Idle::default(),
            profile: Sampler::default(),
        };
        // Without them Fennec still works: the next start tries again.
        let _ = totals::catch_up(&app);
        Ok(Arc::new(app))
    }

    /// Starts what lives as long as the program: the line of works, the wake-ups and the readings.
    pub fn start(self: &Arc<Self>) {
        let worker = Arc::clone(self);
        std::thread::spawn(move || crate::flow::worker::run(&worker));
        let clock = Arc::clone(self);
        std::thread::spawn(move || crate::factory::waking::run(&clock));
        let works = Arc::clone(self);
        self.profile.start(move || works.idle.asking());
    }
}
