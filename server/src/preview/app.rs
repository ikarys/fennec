//! The agent's app, run from a copy of its folder: what it writes never mixes with the changes to accept.

use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;

use crate::engine::Engine;
use crate::error::{ApiError, Result};
use crate::events::Events;
use crate::fennec::Fennec;
use crate::preview::pages::APP;
use crate::stop::Stop;
use crate::store::lock;
use crate::workspace::tree;

/// Lines of output kept, to show why an app does not start.
const OUTPUT_KEPT: usize = 30;
/// Time left to an app to end when Fennec does.
const GOODBYE: Duration = Duration::from_secs(3);

/// Where apps listen: below the ports the system hands out by itself. One of those could be given to somebody else between
/// the moment it is found free and the one the app opens it, and the page would then show another program.
const PORTS: std::ops::Range<u16> = 20_000..30_000;

/// What tells that the files of an app changed: when each was written, and its size.
type Files = BTreeMap<String, (SystemTime, u64)>;

/// An app being run.
#[derive(Debug)]
pub struct App {
    /// Its conversation.
    id: String,
    /// Its files when it was started.
    files: Files,
    /// Where it listens.
    pub port: u16,
    /// The end of what it prints.
    output: Mutex<VecDeque<String>>,
    /// Ends it.
    stop: Stop,
    /// It has not ended.
    alive: AtomicBool,
    /// The user was told that it ended: the next opening tries again.
    told: AtomicBool,
}

/// Where an app stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Opening its page starts it.
    Off,
    /// It runs, or starts.
    Running,
    /// It ended, by itself or stopped by the user, and nothing changed since: only the user starts it again.
    Stopped,
}

/// An app as its page shows it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct AppView {
    /// Where it stands.
    pub state: State,
    /// Where it listens, 0 when it is off.
    pub port: u16,
    /// The end of what it printed.
    pub output: String,
}

/// The app being shown.
// ponytail: one at a time, the last one opened; keep several if switching gets slow
#[derive(Debug, Default)]
pub struct Apps(Mutex<Option<Arc<App>>>);

/// A port nobody listens on, never the same twice in a row: the last app may still be leaving it.
fn free_port() -> io::Result<u16> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let count = u32::from(PORTS.end - PORTS.start);
    for _ in 0..count {
        // From its own process number on: another Fennec looks elsewhere.
        let at = std::process::id().wrapping_add(NEXT.fetch_add(1, Ordering::Relaxed)) % count;
        let port = PORTS.start + at as u16;
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return Ok(port);
        }
    }
    Err(io::ErrorKind::AddrInUse.into())
}

impl App {
    /// Starts it on a thread of its own: the sandbox dies with the thread that started it.
    fn start(
        id: &str,
        work: PathBuf,
        engine: Arc<dyn Engine>,
        events: Events,
    ) -> Result<Arc<Self>> {
        let app = Arc::new(Self {
            id: id.into(),
            files: files(&work),
            port: free_port()?,
            output: Mutex::default(),
            stop: Stop::default(),
            alive: AtomicBool::new(true),
            told: AtomicBool::new(false),
        });
        let running = Arc::clone(&app);
        thread::spawn(move || {
            let ended = engine.serve(
                &work,
                running.port,
                &mut |line| running.keep(line),
                &running.stop,
            );
            if let Err(error) = ended {
                running.keep(error.to_string());
            }
            running.alive.store(false, Ordering::Release);
            events.touched(&running.id);
        });
        Ok(app)
    }

    /// Whether it still runs.
    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    /// The end of what it printed.
    pub fn output(&self) -> String {
        lock(&self.output).iter().map(String::as_str).collect()
    }

    /// Tells that the user saw it ended.
    pub fn tell(&self) {
        self.told.store(true, Ordering::Release);
    }

    /// Ends it and waits for it, so that no copy of it stays behind.
    fn end(&self) {
        self.stop.set();
        let asked = Instant::now();
        while self.is_alive() && asked.elapsed() < GOODBYE {
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Keeps a line it printed.
    fn keep(&self, line: String) {
        let mut output = lock(&self.output);
        if output.len() == OUTPUT_KEPT {
            output.pop_front();
        }
        output.push_back(line);
    }
}

impl Apps {
    /// The app of a conversation. Opening one of its pages starts it, or starts it again after a change.
    pub fn get(&self, fennec: &Fennec, id: &str, opening: bool) -> Result<Arc<App>> {
        let c = fennec.store.get(id)?;
        let work = fennec.store.copies(id).work();
        let mut shown = lock(&self.0);
        let current = shown.clone().filter(|app| app.id == id);
        let fits =
            |app: &App| !app.told.load(Ordering::Acquire) && (c.busy || app.files == files(&work));
        match current {
            Some(app) if !opening || fits(&app) => Ok(app),
            None if !opening => Err(ApiError::new(
                503,
                "The app is not running: open its page first",
            )),
            _ => launch(&mut shown, fennec, id, work),
        }
    }

    /// Where the app of a conversation stands.
    pub fn look(&self, fennec: &Fennec, id: &str) -> AppView {
        let Some(app) = self.of(id) else {
            return AppView {
                state: State::Off,
                port: 0,
                output: String::new(),
            };
        };
        let changed = || app.files != files(&fennec.store.copies(id).work());
        let state = if app.is_alive() {
            State::Running
        } else if changed() {
            State::Off
        } else {
            State::Stopped
        };
        AppView {
            state,
            port: app.port,
            output: app.output(),
        }
    }

    /// Starts the app of a conversation, after ending it when it runs.
    pub fn restart(&self, fennec: &Fennec, id: &str) -> Result<()> {
        self.stop(id);
        let work = fennec.store.copies(id).work();
        launch(&mut lock(&self.0), fennec, id, work).map(drop)
    }

    /// Ends the app of a conversation, if it runs.
    pub fn stop(&self, id: &str) {
        if let Some(app) = self.of(id) {
            app.end();
        }
    }

    /// The conversation whose app runs.
    pub fn running(&self) -> Option<String> {
        let app = lock(&self.0).clone().filter(|app| app.is_alive())?;
        Some(app.id.clone())
    }

    /// Ends the app, whatever its conversation.
    pub fn leave(&self) {
        let app = lock(&self.0).take();
        if let Some(app) = app {
            app.end();
        }
    }

    /// The app of a conversation, when it is the one being shown.
    fn of(&self, id: &str) -> Option<Arc<App>> {
        lock(&self.0).clone().filter(|app| app.id == id)
    }
}

/// Starts the app of a conversation in place of the one being shown.
fn launch(
    shown: &mut Option<Arc<App>>,
    fennec: &Fennec,
    id: &str,
    work: PathBuf,
) -> Result<Arc<App>> {
    if !work.join(APP).is_file() {
        return Err(ApiError::missing("This conversation has no app"));
    }
    if let Some(former) = shown.take() {
        former.stop.set();
    }
    let events = fennec.store.events.clone();
    let app = App::start(id, work, Arc::clone(&fennec.engine), events.clone())?;
    *shown = Some(Arc::clone(&app));
    events.touched(id);
    Ok(app)
}

/// State of the files of an app.
fn files(work: &Path) -> Files {
    let state = |file: &Path| {
        let meta = file.symlink_metadata().ok()?;
        Some((meta.modified().ok()?, meta.len()))
    };
    tree::files(work)
        .into_iter()
        .filter_map(|(path, file)| Some((path, state(&file)?)))
        .collect()
}
