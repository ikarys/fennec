//! Runs a command.

mod output;

use std::cell::Cell;
use std::fs::File;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process_group};
use serde_json::{Value, json};

use crate::tools::args::Args;
use crate::tools::{Output, Tool};

/// Seconds given when none are asked.
const USUAL: usize = 120;
/// Most seconds given.
const LONGEST: usize = 900;
/// Time between two looks at a command, at most.
const PULSE: Duration = Duration::from_millis(100);
/// Bytes after which a command that prints without end is stopped: they are kept in memory.
const FLOOD: u64 = 100_000_000;

/// The tool.
pub struct Shell {
    /// The folder of the work.
    work: PathBuf,
    /// Where outputs are kept.
    outputs: PathBuf,
    /// Commands run so far.
    ran: Cell<usize>,
}

/// How a command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// By itself, with its exit code, or without one when a signal ended it.
    Alone(Option<i32>),
    /// It took too long.
    Late,
    /// It printed too much.
    Flooding,
}

impl Shell {
    /// Runs in `work`, and keeps what commands print in `outputs`.
    pub fn new(work: &Path, outputs: &Path) -> Self {
        Self {
            work: work.into(),
            outputs: outputs.into(),
            ran: Cell::new(0),
        }
    }

    /// Runs a command to its end. Its output goes to a file and not through a pipe: a program it leaves running does
    /// not hold the turn.
    fn execute(&self, command: &str, output: &Path, longest: Duration) -> io::Result<Ended> {
        let file = File::create(output)?;
        let mut child = Command::new("bash")
            .args(["-c", command])
            .current_dir(&self.work)
            .stdin(Stdio::null())
            .stdout(file.try_clone()?)
            .stderr(file.try_clone()?)
            .process_group(0)
            .spawn()?;
        let started = Instant::now();
        let mut pulse = Duration::from_millis(2);
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(Ended::Alone(ExitStatus::code(&status)));
            }
            let ended = if started.elapsed() >= longest {
                Ended::Late
            } else if file.metadata()?.len() > FLOOD {
                Ended::Flooding
            } else {
                thread::sleep(pulse);
                pulse = (pulse * 2).min(PULSE);
                continue;
            };
            kill(&mut child)?;
            return Ok(ended);
        }
    }
}

impl Tool for Shell {
    fn name(&self) -> &'static str {
        "shell"
    }

    fn about(&self) -> &'static str {
        "Runs a bash command in /work and gives what it prints. Each command starts anew in /work: `cd` does not last. \
         Nobody can answer a question it asks. A program that does not end, like a server, is started with & at the \
         end and stopped once it is no longer useful. Prefer read, edit, grep and glob for files."
    }

    fn takes(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "command": { "type": "string" },
                "timeout": { "type": "integer", "description": "Seconds it may take: 120 when not given, 900 at most" },
            },
            "required": ["command"],
        })
    }

    fn run(&self, args: &Args) -> Result<Output, String> {
        let command = args.text("command")?;
        let seconds = args.count("timeout").unwrap_or(USUAL).clamp(1, LONGEST);
        self.ran.set(self.ran.get() + 1);
        let file = self.outputs.join(format!("output-{}.txt", self.ran.get()));
        let started = Instant::now();
        let ended = std::fs::create_dir_all(&self.outputs)
            .and_then(|()| self.execute(command, &file, Duration::from_secs(seconds as u64)))
            .map_err(|error| format!("The command cannot be run: {error}."))?;
        let printed = std::fs::read(&file).unwrap_or_default();
        let printed = output::cut(&String::from_utf8_lossy(&printed), &file);
        let ending = ending(ended, started.elapsed(), seconds);
        let parts = [printed.trim_end(), &ending];
        let said = parts.into_iter().filter(|part| !part.is_empty());
        Ok(said.collect::<Vec<_>>().join("\n").into())
    }
}

/// Ends a command and all it started.
fn kill(child: &mut Child) -> io::Result<()> {
    let group = i32::try_from(child.id()).ok().and_then(Pid::from_raw);
    if let Some(group) = group {
        // An error only means that it just ended by itself.
        let _ = kill_process_group(group, Signal::KILL);
    }
    child.wait().map(drop)
}

/// What is said of the end of a command. Nothing when it went well and quickly.
fn ending(ended: Ended, spent: Duration, seconds: usize) -> String {
    // The time of a quick command is noise, and would make two same results look different.
    let spent = match spent.as_secs() {
        ..10 => String::new(),
        spent => format!(", {spent} s"),
    };
    match ended {
        Ended::Alone(Some(0)) => format!("[done{spent}]"),
        Ended::Alone(Some(code)) => format!("[exit code {code}{spent}]"),
        Ended::Alone(None) => format!("[ended by a signal{spent}]"),
        Ended::Late => format!(
            "[Stopped after {seconds} s, with all it started. Give a longer timeout if it needs one, or start it with \
             & if it does not end by itself.]"
        ),
        Ended::Flooding => "[Stopped: it printed too much.]".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::run;

    /// What the model reads of a command.
    fn shell(command: &str, timeout: usize) -> String {
        let work = tempfile::tempdir().unwrap();
        let tool = Shell::new(work.path(), &work.path().join("outputs"));
        run(&tool, json!({ "command": command, "timeout": timeout })).unwrap()
    }

    #[test]
    fn what_is_printed_comes_with_how_it_ended() {
        assert_eq!(shell("echo out; echo err >&2", 9), "out\nerr\n[done]");
        assert_eq!(shell("exit 3", 9), "[exit code 3]");
        assert_eq!(shell("kill -9 $$", 9), "[ended by a signal]");
        assert_eq!(shell("cat", 9), "[done]", "nothing to read");
    }

    #[test]
    fn a_program_left_running_does_not_hold_the_turn() {
        let started = Instant::now();
        assert_eq!(shell("sleep 5 & echo started", 9), "started\n[done]");
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn a_command_that_takes_too_long_is_stopped_with_all_it_started() {
        let said = shell("echo $$; (sleep 60 & wait); echo never", 1);
        let group = said.lines().next().unwrap().parse().ok();
        assert!(said.contains("Stopped after 1 s") && !said.contains("never"));
        let gone = || kill_process_group(Pid::from_raw(group.unwrap()).unwrap(), Signal::CONT);
        // The orphan is collected by the system a moment later.
        assert!((0..100).any(|_| {
            thread::sleep(Duration::from_millis(20));
            gone().is_err()
        }));
    }
}
