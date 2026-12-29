//! Compares the engines on the same tasks: `cargo run --example compare -- own,opencode 3 bug page`.
//!
//! All arguments may be left out: both engines, one run, every task. The model is the one that answers at
//! `FENNEC_MODEL_URL`, as for Fennec; nothing is loaded or stopped. Build Fennec first: `cargo build --release`.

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

/// What to compare.
#[derive(Debug, PartialEq, Eq)]
struct Asked {
    /// Names of the engines.
    engines: Vec<String>,
    /// How many times each task is done.
    runs: usize,
    /// Names of the tasks, all of them when empty.
    tasks: Vec<String>,
}

impl Asked {
    /// Reads the arguments.
    fn from(mut args: impl Iterator<Item = String>) -> Result<Self, Box<dyn Error>> {
        let engines = args.next().unwrap_or_else(|| "own,opencode".into());
        let asked = Self {
            engines: engines.split(',').map(Into::into).collect(),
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
    let engines = asked
        .engines
        .iter()
        .map(|engine| Fennec::start(engine, &door))
        .collect::<Result<Vec<_>, _>>()?;
    let mut scores = vec![Score::default(); engines.len()];
    for run in 1..=asked.runs {
        for task in TASKS.iter().filter(|task| asked.wants(task)) {
            // One after the other: they share the model.
            for (engine, score) in engines.iter().zip(&mut scores) {
                door.forget();
                let done = engine.work(task, &door)?;
                let verdict = (task.check)(&done, &door);
                println!(
                    "{run} {:<8} {:<9} {}",
                    task.name,
                    engine.name,
                    score::line(&done, &verdict)
                );
                score.add(&done, verdict.is_ok());
            }
        }
    }
    for (engine, score) in engines.iter().zip(&scores) {
        println!("{:<9} {score}", engine.name);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(args: &[&str]) -> Result<Asked, Box<dyn Error>> {
        Asked::from(args.iter().map(ToString::to_string))
    }

    #[test]
    fn everything_is_compared_once_unless_told_otherwise() {
        let all = asked(&[]).unwrap();
        assert_eq!((all.engines.len(), all.runs), (2, 1));
        assert!(TASKS.iter().all(|task| all.wants(task)));
        let some = asked(&["own", "3", "bug"]).unwrap();
        assert_eq!((some.engines, some.runs), (vec!["own".into()], 3));
        assert!(asked(&["own", "many"]).is_err() && asked(&["own", "1", "nothing"]).is_err());
    }
}
