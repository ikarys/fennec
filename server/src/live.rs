//! What each agent does now, told to the open pages as it happens. Nothing of it is saved before the turn ends.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use fennec_core::conversation::Phase;
use fennec_core::live::Live;
use fennec_core::machine::Errand;
use fennec_core::view::steps::Doings;
use fennec_engine::protocol::Report;
use serde_json::Value;

use crate::engine::Hear;
use crate::fennec::Fennec;
use crate::stop::Stop;
use crate::store::{lock, now};

/// Shortest time between two news of the same turn: more would only be drawn for nothing.
const PULSE: Duration = Duration::from_millis(100);

/// The turns that run, by conversation.
#[derive(Debug, Default)]
pub struct Lives(Mutex<HashMap<String, Live>>);

impl Lives {
    /// A turn starts. It takes the place of the last one.
    pub fn begin(&self, id: &str, live: Live) {
        lock(&self.0).insert(id.into(), live);
    }

    /// What a turn did so far. It stays until `end`: its place in the page is taken by what came of it.
    pub fn get(&self, id: &str) -> Option<Live> {
        lock(&self.0).get(id).cloned()
    }

    /// What came of the turn is about to be in the conversation.
    pub fn end(&self, id: &str) {
        lock(&self.0).remove(id);
    }

    /// What a page shows of it.
    pub fn view(&self, id: &str) -> Option<Doings> {
        lock(&self.0).get(id).map(Doings::of)
    }

    /// The command of a turn that waits for the user, `None` once it does not.
    pub fn asks(&self, id: &str, errand: Option<Errand>) {
        self.change(id, |live| live.asks = errand);
    }

    /// Something happened in a turn.
    fn change<T>(&self, id: &str, change: impl FnOnce(&mut Live) -> T) -> Option<T> {
        lock(&self.0).get_mut(id).map(change)
    }
}

/// Runs a turn that was begun, and tells the open pages what it does. `on_step` hears each step that starts.
pub fn follow<T>(
    app: &Fennec,
    id: &str,
    on_step: &mut dyn FnMut(&str),
    turn: impl FnOnce(&mut Hear) -> T,
) -> T {
    let (ended, news) = (Stop::default(), AtomicBool::new(true));
    std::thread::scope(|scope| {
        // Dropped even when the turn panics, or the scope would wait for ever.
        let _end = End(&ended);
        scope.spawn(|| {
            while !ended.wait(PULSE) {
                if news.swap(false, Ordering::Relaxed) {
                    tell(app, id);
                }
            }
        });
        turn(&mut |report| {
            let said = hear(app, id, report, on_step);
            news.store(true, Ordering::Relaxed);
            said.map(Value::String)
        })
    })
}

/// Sets a flag once dropped.
struct End<'a>(&'a Stop);

impl Drop for End<'_> {
    fn drop(&mut self) {
        self.0.set();
    }
}

/// Tells the open pages what a turn does now.
pub fn tell(app: &Fennec, id: &str) {
    if app.store.events.heard()
        && let Some(doings) = app.lives.view(id)
    {
        app.store.events.live(id, doings);
    }
}

/// Gives the agent what the user said meanwhile. In a talk, what it did so far leaves the turn that runs for the log,
/// above these words; a note for a work is there already. Nobody speaks to a turn asked apart, nor to one that writes
/// for Fennec alone.
fn between(app: &Fennec, id: &str) -> Option<String> {
    let listens = app.lives.change(id, |live| !live.silent)?;
    let c = app.store.get(id).ok()?;
    if !listens || c.waiting.is_empty() && c.unread_notes().is_empty() {
        return None;
    }
    let stop = app.store.stop(id).ok()?;
    let read = app.store.update(id, |c| {
        // Taken back or stopped meanwhile: it is not read.
        if stop.is_set() {
            return None;
        }
        if c.phase == Phase::Working {
            return c.read_notes();
        }
        if c.waiting.is_empty() || c.host_waits() {
            return None;
        }
        let did = app.lives.change(id, |live| {
            // Their details are kept under these numbers, whatever happens to the rest of the turn.
            c.next_step = live.next_step;
            std::mem::take(&mut live.steps)
        });
        c.read_midway(did?, now())
    });
    read.ok()?
}

/// Takes what the engine reports. Gives what to answer it.
fn hear(app: &Fennec, id: &str, report: Report, on_step: &mut dyn FnMut(&str)) -> Option<String> {
    let lives = &app.lives;
    match report {
        Report::Said { text } => lives.change(id, |live| live.say(&text)),
        Report::Preparing { tool } => lives.change(id, |live| live.prepare(tool, now())),
        Report::Waiting { tokens } => lives.change(id, |live| live.wait(tokens, now())),
        Report::Step { text } => {
            on_step(&text);
            lives.change(id, |live| live.begin(text, now()))
        }
        Report::Printed { text } => lives.change(id, |live| live.print(text)),
        Report::Done { ms, gave, detail } => {
            if let Some(Some(step)) = lives.change(id, |live| live.end(ms, gave)) {
                // A step that cannot be opened is no reason to stop the work.
                let _ = app.store.copies(id).details().keep(step, &detail);
            }
            None
        }
        Report::Wrote { tokens, ms } => lives.change(id, |live| live.count(tokens, ms)),
        Report::Between => return between(app, id),
        // The rest is for who runs the engine.
        Report::Call { .. }
        | Report::Session { .. }
        | Report::Spent { .. }
        | Report::Answer { .. }
        | Report::Failed { .. } => None,
    };
    None
}
