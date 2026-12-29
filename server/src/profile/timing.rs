//! Named durations, added up for the life of the process.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::store::lock;

/// Totals by name. Global, so that measuring something never changes how it is called.
static TOTALS: Mutex<BTreeMap<&'static str, Total>> = Mutex::new(BTreeMap::new());

/// What was measured under one name.
#[derive(Debug, Clone, Copy, Default)]
struct Total {
    /// How many times.
    count: u32,
    /// All of them together.
    total: Duration,
    /// The longest.
    max: Duration,
}

/// What was measured under one name, in milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Timing {
    /// What was measured.
    pub name: &'static str,
    /// How many times.
    pub count: u32,
    /// All of them together.
    pub total_ms: f64,
    /// On average.
    pub mean_ms: f64,
    /// The longest.
    pub max_ms: f64,
}

/// Measures until it is dropped.
#[derive(Debug)]
#[must_use = "it measures until it is dropped"]
pub struct Span {
    /// What is measured.
    name: &'static str,
    /// Since when.
    started: Instant,
}

/// Starts to measure.
pub fn span(name: &'static str) -> Span {
    Span {
        name,
        started: Instant::now(),
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        record(self.name, self.started.elapsed());
    }
}

/// Adds what was measured elsewhere.
pub fn record(name: &'static str, spent: Duration) {
    let mut totals = lock(&TOTALS);
    let total = totals.entry(name).or_default();
    total.count = total.count.saturating_add(1);
    total.total += spent;
    total.max = total.max.max(spent);
}

/// Everything measured so far, the longest total first.
pub fn all() -> Vec<Timing> {
    let ms = |time: Duration| time.as_secs_f64() * 1000.0;
    let mut timings: Vec<Timing> = lock(&TOTALS)
        .iter()
        .map(|(name, Total { count, total, max })| Timing {
            name,
            count: *count,
            total_ms: ms(*total),
            mean_ms: ms(*total) / f64::from(*count),
            max_ms: ms(*max),
        })
        .collect();
    timings.sort_by(|a, b| b.total_ms.total_cmp(&a.total_ms));
    timings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_of_a_name_add_up() {
        for _ in 0..2 {
            let _span = span("test span");
            std::thread::sleep(Duration::from_millis(5));
        }
        let timing = all()
            .into_iter()
            .find(|timing| timing.name == "test span")
            .unwrap();
        assert_eq!(timing.count, 2);
        assert!(
            timing.total_ms >= 10.0 && timing.max_ms <= timing.total_ms && timing.mean_ms >= 5.0
        );
    }
}
