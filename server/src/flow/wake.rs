//! The first answer after a long idle time takes seconds more: they are spent while the user still types.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::engine::Ask;
use crate::fennec::Fennec;
use crate::stop::Stop;
use crate::store::lock;
use fennec_core::mind::Mind;

/// Time without a request after which the model is cold.
const COLD: Duration = Duration::from_secs(300);

/// How the model is being used.
#[derive(Debug, Default)]
pub struct Idle(Mutex<State>);

/// Uses of the model.
#[derive(Debug, Default)]
struct State {
    /// Requests in progress.
    asking: usize,
    /// End of the last one.
    last: Option<Instant>,
}

/// A request in progress, until dropped.
#[derive(Debug)]
pub struct Use<'a>(&'a Idle);

impl Idle {
    /// Tells that a request runs.
    pub fn hold(&self) -> Use<'_> {
        lock(&self.0).asking += 1;
        Use(self)
    }

    /// Whether a request runs.
    pub fn asking(&self) -> bool {
        lock(&self.0).asking > 0
    }

    /// True once when the model is cold: the caller then wakes it.
    fn take_cold(&self) -> bool {
        let mut state = lock(&self.0);
        let cold = state.asking == 0 && state.last.is_none_or(|last| last.elapsed() >= COLD);
        if cold {
            state.last = Some(Instant::now());
        }
        cold
    }
}

impl Drop for Use<'_> {
    fn drop(&mut self) {
        let mut state = lock(&self.0.0);
        state.asking -= 1;
        state.last = Some(Instant::now());
    }
}

/// Wakes the model in the background, when it has not been used for a while.
pub fn wake(app: &Arc<Fennec>) {
    if !app.idle.take_cold() {
        return;
    }
    let app = Arc::clone(app);
    thread::spawn(move || {
        let Ok(folder) = tempfile::Builder::new().prefix("fennec-wake-").tempdir() else {
            return;
        };
        let (work, memory) = (folder.path().join("work"), folder.path().join("engine"));
        // One that is not loaded is left so: the session may want another.
        let model = app
            .models
            .answering(&Mind::default())
            .filter(|one| one.known.up);
        if let Some(one) = model
            && let Ok(model) = app.models.relay.lend(one.model)
            && std::fs::create_dir_all(&work).is_ok()
        {
            let ask = Ask {
                prompt: Some("hello"),
                model: &model,
                effort: "",
                context: None,
                painter: None,
                work: &work,
                memory: &memory,
                session: None,
                session_length: None,
                past: None,
                large: &[],
                guide: None,
                skills: &[],
                remembers: None,
                lent: &[],
                throwaway: false,
                keeps_pictures: false,
                shell: true,
                timeout: Duration::from_secs(60),
            };
            app.engine.ask(&ask, &mut |_| None, &Stop::default());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_in_use_or_just_used_is_not_cold() {
        let idle = Idle::default();
        let running = idle.hold();
        assert!(idle.asking() && !idle.take_cold());
        drop(running);
        assert!(!idle.asking() && !idle.take_cold());
        assert!(Idle::default().take_cold());
    }
}
