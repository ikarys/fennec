//! What a comparison counts.

use std::fmt;
use std::time::Duration;

use crate::fennec::Done;

/// What an engine did over all its runs.
#[derive(Debug, Clone, Default)]
pub struct Score {
    /// Tasks whose check passed.
    passed: usize,
    /// Tasks done.
    tasks: usize,
    /// Time spent.
    took: Duration,
    /// Tokens read.
    read: u64,
    /// Tokens written.
    written: u64,
    /// Tools used.
    steps: usize,
}

impl Score {
    /// Counts one more task.
    pub fn add(&mut self, done: &Done, passed: bool) {
        self.passed += usize::from(passed);
        self.tasks += 1;
        self.took += done.took;
        self.read += done.read;
        self.written += done.written;
        self.steps += done.steps;
    }
}

impl fmt::Display for Score {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (passed, tasks) = (self.passed, self.tasks);
        write!(f, "{passed}/{tasks} passed  ")?;
        costs(f, self.took, self.read, self.written, self.steps)
    }
}

/// One task, in one line: what it cost, and what went wrong.
pub fn line(done: &Done, verdict: &Result<(), String>) -> String {
    let mut one = Score::default();
    one.add(done, verdict.is_ok());
    match verdict {
        Ok(()) => one.to_string(),
        Err(why) => format!("{one}  {}", why.trim()),
    }
}

/// Writes what was spent.
fn costs(
    f: &mut fmt::Formatter<'_>,
    took: Duration,
    read: u64,
    written: u64,
    steps: usize,
) -> fmt::Result {
    let seconds = took.as_secs();
    write!(
        f,
        "{seconds:>5} s {read:>9} read {written:>7} written {steps:>4} steps"
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn tasks_add_up_and_a_failure_says_why() {
        let done = Done {
            work: PathBuf::new(),
            answer: String::new(),
            took: Duration::from_secs(70),
            read: 1000,
            written: 20,
            steps: 3,
        };
        let mut score = Score::default();
        score.add(&done, true);
        score.add(&done, false);
        let told = score.to_string();
        assert!(
            told.starts_with("1/2 passed") && told.contains("140 s") && told.contains("2000 read")
        );
        assert!(line(&done, &Err("too short\n".into())).ends_with("too short"));
    }
}
