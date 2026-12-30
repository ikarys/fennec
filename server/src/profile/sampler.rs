//! Reads the use of the machine every two seconds, only while an agent works or someone looks.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::profile::timing::{self, Timing};
use crate::profile::usage::{Meter, Sample, gpus};
use crate::store::lock;

/// Time between two readings.
const EVERY: Duration = Duration::from_secs(2);
/// Readings kept: ten minutes.
const KEPT: usize = 300;
/// How long a look keeps the readings going.
const LOOKED_AT: Duration = Duration::from_secs(10);

/// What the page of figures shows.
#[derive(Debug, Serialize)]
pub struct Profile {
    /// Readings, oldest first.
    pub samples: Vec<Sample>,
    /// Where the time goes, the longest first.
    pub timings: Vec<Timing>,
}

/// Keeps the last readings.
#[derive(Debug, Clone, Default)]
pub struct Sampler(Arc<Mutex<State>>);

/// What the sampler remembers.
#[derive(Debug, Default)]
struct State {
    /// The last readings.
    samples: VecDeque<Sample>,
    /// Last time someone looked.
    looked: Option<Instant>,
}

impl Sampler {
    /// Starts reading for the life of the process. `works` tells whether an agent works.
    pub fn start(&self, works: impl Fn() -> bool + Send + 'static) {
        let sampler = self.clone();
        thread::spawn(move || {
            let mut meter = Meter::new();
            loop {
                if works() || sampler.is_looked_at() {
                    sampler.keep(meter.read(gpus()));
                }
                thread::sleep(EVERY);
            }
        });
    }

    /// The figures, for someone who looks at them.
    pub fn look(&self) -> Profile {
        let mut state = lock(&self.0);
        state.looked = Some(Instant::now());
        Profile {
            samples: state.samples.iter().cloned().collect(),
            timings: timing::all(),
        }
    }

    /// Someone looked a moment ago.
    fn is_looked_at(&self) -> bool {
        lock(&self.0)
            .looked
            .is_some_and(|at| at.elapsed() < LOOKED_AT)
    }

    /// Keeps a reading, and forgets the oldest.
    fn keep(&self, sample: Sample) {
        let samples = &mut lock(&self.0).samples;
        if samples.len() == KEPT {
            samples.pop_front();
        }
        samples.push_back(sample);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_readings_are_forgotten() {
        let sampler = Sampler::default();
        assert!(!sampler.is_looked_at());
        for at in [1.0].into_iter().chain([2.0; KEPT]) {
            sampler.keep(Sample {
                at,
                ..Sample::default()
            });
        }
        let samples = sampler.look().samples;
        assert_eq!((samples.len(), samples[0].at), (KEPT, 2.0));
        assert!(sampler.is_looked_at());
    }
}
