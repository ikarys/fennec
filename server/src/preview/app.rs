//! The agent's app, run from a copy of its folder: what it writes never mixes with the changes to accept.

use std::collections::{BTreeMap, VecDeque};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use crate::engine::Engine;
use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::preview::pages::APP;
use crate::stop::Stop;
use crate::store::lock;
use crate::workspace::tree;

/// Lines of output kept, to show why an app does not start.
const OUTPUT_KEPT: usize = 30;
/// Time left to an app to end when Fennec does.
const GOODBYE: Duration = Duration::from_secs(3);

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

/// The app being shown.
// ponytail: one at a time, the last one opened; keep several if switching gets slow
#[derive(Debug, Default)]
pub struct Apps(Mutex<Option<Arc<App>>>);

impl App {
    /// Starts it on a thread of its own: the sandbox dies with the thread that started it.
    fn start(id: &str, work: PathBuf, engine: Arc<dyn Engine>) -> Result<Arc<Self>> {
        let app = Arc::new(Self {
            id: id.into(),
            files: files(&work),
            port: TcpListener::bind("127.0.0.1:0")?.local_addr()?.port(),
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
            _ if !work.join(APP).is_file() => {
                Err(ApiError::missing("This conversation has no app"))
            }
            _ => {
                if let Some(former) = shown.take() {
                    former.stop.set();
                }
                let app = App::start(id, work, Arc::clone(&fennec.engine))?;
                *shown = Some(Arc::clone(&app));
                Ok(app)
            }
        }
    }

    /// Ends the app of a conversation, if it runs.
    pub fn stop(&self, id: &str) {
        if let Some(app) = lock(&self.0).as_ref().filter(|app| app.id == id) {
            app.stop.set();
        }
    }

    /// Ends the app and waits for it, so that no copy of it stays behind.
    pub fn leave(&self) {
        let Some(app) = lock(&self.0).take() else {
            return;
        };
        app.stop.set();
        let asked = Instant::now();
        while app.is_alive() && asked.elapsed() < GOODBYE {
            thread::sleep(Duration::from_millis(50));
        }
    }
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
