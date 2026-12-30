//! Tries the engine on known tasks, with a real model: `cargo run --example trial -- 3 bug page`.
//!
//! All arguments may be left out: one run, every task. The model is the one Fennec takes when
//! none is chosen: the one that is loaded, on the servers of `FENNEC_MODEL_URL`. Build Fennec first: `cargo build --release`.

#![cfg_attr(test, allow(clippy::unwrap_used))]

mod door;
mod fennec;
mod score;
mod sealed;
mod tasks;

use std::error::Error;

use crate::door::Door;
use crate::fennec::Fennec;
use crate::score::Score;
use crate::tasks::{TASKS, Task};

/// What to try.
#[derive(Debug, PartialEq, Eq)]
struct Asked {
    /// How many times each task is done.
    runs: usize,
    /// Names of the tasks, all of them when empty.
    tasks: Vec<String>,
}

impl Asked {
    /// Reads the arguments.
    fn from(mut args: impl Iterator<Item = String>) -> Result<Self, Box<dyn Error>> {
        let asked = Self {
            runs: args.next().map_or(Ok(1), |runs| runs.parse())?,
            tasks: args.collect(),
        };
        match asked
            .tasks
            .iter()
            .find(|name| !TASKS.iter().any(|task| task.name == **name))
        {
            Some(unknown) => Err(format!("no task is called {unknown}").into()),
            None => Ok(asked),
        }
    }

    /// Whether a task is wanted.
    fn wants(&self, task: &Task) -> bool {
        self.tasks.is_empty() || self.tasks.iter().any(|name| name == task.name)
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let asked = Asked::from(std::env::args().skip(1))?;
    let door = Door::open()?;
    let (fennec, mut score) = (Fennec::start()?, Score::default());
    for run in 1..=asked.runs {
        for task in TASKS.iter().filter(|task| asked.wants(task)) {
            door.forget();
            let done = fennec.work(task, &door)?;
            let verdict = (task.check)(&done, &door);
            println!("{run} {:<8} {}", task.name, score::line(&done, &verdict));
            score.add(&done, verdict.is_ok());
        }
    }
    println!("{score}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(args: &[&str]) -> Result<Asked, Box<dyn Error>> {
        Asked::from(args.iter().map(ToString::to_string))
    }

    #[test]
    fn everything_is_tried_once_unless_told_otherwise() {
        let all = asked(&[]).unwrap();
        assert_eq!(all.runs, 1);
        assert!(TASKS.iter().all(|task| all.wants(task)));
        let some = asked(&["3", "bug"]).unwrap();
        assert_eq!((some.runs, some.tasks), (3, vec!["bug".into()]));
        assert!(asked(&["many"]).is_err() && asked(&["1", "nothing"]).is_err());
    }
}
