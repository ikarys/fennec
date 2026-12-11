//! The pids of the host commands fennec is running, so the server can refuse their API calls.

use std::sync::Mutex;

static ROOTS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// A host command fennec started: its pid stays a root until this is dropped.
#[must_use]
pub struct Tracked(u32);

impl Drop for Tracked {
    fn drop(&mut self) {
        let mut roots = ROOTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(index) = roots.iter().position(|&pid| pid == self.0) {
            roots.swap_remove(index);
        }
    }
}

/// Records that `pid` is a host command fennec is running right now.
pub fn track(pid: u32) -> Tracked {
    ROOTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(pid);
    Tracked(pid)
}

/// The pids of the host commands fennec is running right now.
pub fn roots() -> Vec<u32> {
    ROOTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tracked_pid_is_a_root_until_dropped() {
        let pid = u32::MAX - 7;

        let tracked = track(pid);
        assert!(roots().contains(&pid));

        drop(tracked);
        assert!(!roots().contains(&pid));
    }
}
