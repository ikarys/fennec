//! The servers the user starts from the folder of a project. One lives on whatever session is looked at, until it is
//! stopped or Fennec ends.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use fennec_core::servers::{self, Clues, JUST, PACKAGE, Recipe, Server, address, marks};
use fennec_core::view::servers::{Offers, Run, ServerView, ServersView};
use rustix::process::Signal;
use tokio::sync::broadcast::error::RecvError;

use crate::error::{ApiError, Result};
use crate::events::Events;
use crate::fennec::Fennec;
use crate::machine::terminal::Terminal;
use crate::store::lock;

/// Time left to a server to end well: Docker Compose stops its containers meanwhile.
const GRACE: Duration = Duration::from_secs(12);
/// Time a server that was forced to end takes to be gone.
const GOODBYE: Duration = Duration::from_secs(1);
/// Time between two looks at one that ends.
const PULSE: Duration = Duration::from_millis(30);
/// Bytes of a line that are read to find an address.
const LONGEST_LINE: usize = 16 * 1024;
/// The most folders of a project that are looked in for what they can start.
const MOST_FOLDERS: usize = 60;
/// The most that is read of a file that says it.
const LARGEST_CLUE: u64 = 512 * 1024;
/// Folders of a project that hold what others wrote.
const NOT_THEIRS: [&str; 3] = ["node_modules", "target", "vendor"];

/// The servers that were started, by number.
#[derive(Default)]
pub struct Runs {
    /// The last run of each.
    all: Mutex<HashMap<u64, Arc<Started>>>,
    /// How many were started.
    rounds: AtomicU64,
}

/// A server that was started.
struct Started {
    /// Where it runs.
    terminal: Arc<Terminal>,
    /// Which start this is.
    round: u64,
    /// Where it answers, "" while nobody knows it.
    address: Mutex<String>,
    /// The user wants it to end.
    stopped: AtomicBool,
}

impl Started {
    /// Where it stands.
    fn run(&self) -> Run {
        match (self.terminal.ended(), self.stopped.load(Ordering::Acquire)) {
            (None, false) => Run::On(lock(&self.address).clone()),
            (None, true) => Run::Ending,
            (Some(_), true) => Run::Off,
            (Some(code), false) => Run::Over(code),
        }
    }

    /// Asks it to end.
    fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
        self.terminal.signal(Signal::TERM);
    }

    /// Waits for its end, which is forced once it had its time.
    fn end(&self) {
        if !self.ends_within(GRACE) {
            self.terminal.signal(Signal::KILL);
            self.ends_within(GOODBYE);
        }
    }

    /// Waits for its end, and says whether it came.
    fn ends_within(&self, time: Duration) -> bool {
        let asked = Instant::now();
        while !self.terminal.is_over() && asked.elapsed() < time {
            thread::sleep(PULSE);
        }
        self.terminal.is_over()
    }

    /// Reads what it prints until it ends, for its address, and tells the pages what changes.
    fn follow(&self, events: &Events) {
        let (shown, mut news) = self.terminal.look();
        let mut line = shown.to_vec();
        loop {
            self.find(&mut line, events);
            if self.terminal.is_over() {
                break;
            }
            match news.blocking_recv() {
                Ok(piece) => line.extend_from_slice(&piece),
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            }
        }
        events.arranged();
    }

    /// Looks for its address in the lines that are whole, and only keeps the one that is not.
    fn find(&self, line: &mut Vec<u8>, events: &Events) {
        if !lock(&self.address).is_empty() {
            line.clear();
            return;
        }
        let whole = line.iter().rposition(|byte| *byte == b'\n');
        let whole = whole.map_or(0, |at| at + 1);
        let found = address(&String::from_utf8_lossy(&line[..whole]));
        line.drain(..whole);
        if line.len() > LONGEST_LINE {
            line.clear();
        }
        if let Some(found) = found {
            *lock(&self.address) = found;
            events.arranged();
        }
    }
}

impl Runs {
    /// Starts a server of a project. One that runs is ended first.
    pub fn start(&self, app: &Fennec, project: &str, id: u64) -> Result<()> {
        let recipe = app.servers.read().get(project, id)?.recipe.clone();
        let folder = Path::new(project).join(&recipe.inside);
        if !folder.is_dir() {
            let gone = format!("there is no folder {} any more", folder.display());
            return Err(ApiError::invalid(gone));
        }
        self.stop(id);
        if let Some(former) = self.get(id) {
            former.end();
        }
        let command = match recipe.port {
            Some(port) => format!("export PORT={port}\n{}", recipe.command),
            None => recipe.command,
        };
        let mut all = lock(&self.all);
        if all.get(&id).is_some_and(|one| !one.terminal.is_over()) {
            return Err(ApiError::busy("it was just started"));
        }
        let terminal = Terminal::start(&folder, Some(&command), || ())
            .map_err(|error| ApiError::new(500, format!("it cannot be started: {error}")))?;
        let known = recipe.port.map(|port| format!("http://localhost:{port}"));
        let started = Arc::new(Started {
            terminal,
            round: self.rounds.fetch_add(1, Ordering::Relaxed) + 1,
            address: Mutex::new(known.unwrap_or_default()),
            stopped: AtomicBool::new(false),
        });
        all.insert(id, Arc::clone(&started));
        drop(all);
        let events = app.store.events.clone();
        events.arranged();
        thread::spawn(move || started.follow(&events));
        Ok(())
    }

    /// Asks a server to end, if it runs, without waiting for it.
    pub fn stop(&self, id: u64) {
        let Some(running) = self.get(id).filter(|one| !one.terminal.is_over()) else {
            return;
        };
        running.stop();
        thread::spawn(move || running.end());
    }

    /// Ends all of them, and waits for it.
    pub fn leave(&self) {
        let all: Vec<_> = lock(&self.all).values().map(Arc::clone).collect();
        all.iter().for_each(|one| one.stop());
        all.iter().for_each(|one| one.end());
    }

    /// The terminal a server was started in.
    pub fn terminal(&self, id: u64) -> Result<Arc<Terminal>> {
        self.get(id)
            .map(|one| Arc::clone(&one.terminal))
            .ok_or_else(|| ApiError::missing("this server was not started"))
    }

    /// Where a server stands, and which start it is.
    pub fn look(&self, id: u64) -> (Run, u64) {
        self.get(id)
            .map_or((Run::Off, 0), |one| (one.run(), one.round))
    }

    /// The last run of a server.
    fn get(&self, id: u64) -> Option<Arc<Started>> {
        lock(&self.all).get(&id).cloned()
    }
}

/// The servers of a project, as the page shows them.
pub fn show(app: &Fennec, project: &str) -> ServersView {
    let servers = app.servers.read();
    let view = |server: &Server| {
        let (run, round) = app.machine.servers.look(server.id);
        ServerView::of(server, run, round)
    };
    ServersView::of(servers.of(project).iter().map(view).collect())
}

/// Adds a server to a project or changes one. One that runs goes on as it was started.
pub fn write(app: &Fennec, project: &str, id: Option<u64>, recipe: Recipe) -> Result<u64> {
    let id = app
        .servers
        .change(|servers| Ok(servers.write(project, id, recipe)?))?;
    app.store.events.arranged();
    Ok(id)
}

/// Stops a server and forgets it.
pub fn remove(app: &Fennec, project: &str, id: u64) -> Result<()> {
    app.servers
        .change(|servers| Ok(servers.remove(project, id)?))?;
    app.machine.servers.stop(id);
    app.store.events.arranged();
    Ok(())
}

/// Stops those of a project that leaves Fennec. They are known again when it comes back.
pub fn leave(app: &Fennec, project: &str) {
    for server in app.servers.read().of(project) {
        app.machine.servers.stop(server.id);
    }
}

/// What a project can start, read in its folder and in those right in it. Nothing is run.
pub fn offers(app: &Fennec, project: &str) -> Offers {
    let root = Path::new(project);
    let mut folders = vec![clues(root, String::new())];
    let inside = fs::read_dir(root).into_iter().flatten().flatten();
    let mut names: Vec<_> = inside
        // Not through a link: it can lead anywhere.
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.') && !NOT_THEIRS.contains(&name.as_str()))
        .collect();
    names.sort();
    names.truncate(MOST_FOLDERS);
    folders.extend(names.into_iter().map(|name| clues(&root.join(&name), name)));
    Offers {
        offers: servers::offers(&folders, app.servers.read().of(project)),
    }
}

/// What a folder holds that tells how to start it.
fn clues(folder: &Path, inside: String) -> Clues {
    let read = |name: &str| read_start(&folder.join(name)).unwrap_or_default();
    Clues {
        inside,
        names: marks()
            .filter(|name| folder.join(name).is_file())
            .map(String::from)
            .collect(),
        package: read(PACKAGE),
        just: JUST
            .into_iter()
            .map(read)
            .find(|text| !text.is_empty())
            .unwrap_or_default(),
    }
}

/// A text file, as far as it is worth reading. Only a real file: a pipe would be waited for.
fn read_start(path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(LARGEST_CLUE)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}
