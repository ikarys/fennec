//! A flag a thread can wait on: stops a work, an answer or an app.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

/// Shared by who stops and what is stopped.
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<(Mutex<bool>, Condvar)>);

impl Stop {
    /// Asks to stop.
    pub fn set(&self) {
        *crate::store::lock(&self.0.0) = true;
        self.0.1.notify_all();
    }

    /// Forgets a former stop, before something new starts.
    pub fn clear(&self) {
        *crate::store::lock(&self.0.0) = false;
    }

    /// Whether it was asked to stop.
    pub fn is_set(&self) -> bool {
        *crate::store::lock(&self.0.0)
    }

    /// Waits at most `delay`. True as soon as it is asked to stop.
    pub fn wait(&self, delay: Duration) -> bool {
        let set = crate::store::lock(&self.0.0);
        let (set, _) = self
            .0
            .1
            .wait_timeout_while(set, delay, |set| !*set)
            .unwrap_or_else(PoisonError::into_inner);
        *set
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_waiting_thread_hears_the_stop() {
        let stop = Stop::default();
        assert!(!stop.wait(Duration::from_millis(1)));
        let other = stop.clone();
        let waiting = std::thread::spawn(move || other.wait(Duration::from_secs(30)));
        stop.set();
        assert!(waiting.join().unwrap() && stop.is_set());
        stop.clear();
        assert!(!stop.is_set());
    }
}
