//! Runs a program to its end, line by line, unless it is stopped or takes too long.

use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use fennec_core::text::tail;
use rustix::process::{Pid, Signal, kill_process_group};

use crate::stop::Stop;

/// How often a running program is looked at.
const PULSE: Duration = Duration::from_millis(100);
/// Time left to a program to put its things in order once it is asked to end.
const GRACE: Duration = Duration::from_secs(2);
/// Characters of its complaints worth keeping.
const ERRORS_KEPT: usize = 2000;

/// How a program ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// Its exit code; `None` when it was stopped or took too long.
    pub code: Option<i32>,
    /// The end of what it wrote to its error output.
    pub errors: String,
}

impl Ended {
    /// Why it gave no answer.
    pub fn why(&self) -> String {
        match (self.code, self.errors.trim()) {
            (None, _) => "stopped or timed out".into(),
            (_, "") => "the engine stopped without an answer".into(),
            (_, errors) => errors.into(),
        }
    }
}

/// Runs a program that has nothing to read. `on_line` hears each line it prints, with its line break.
///
/// The caller waits here to the end: a sandbox dies with the thread that started it.
pub fn run(
    command: &mut Command,
    on_line: &mut dyn FnMut(String),
    stop: &Stop,
    timeout: Duration,
) -> io::Result<Ended> {
    run_with(command, Stdio::null(), on_line, stop, timeout)
}

/// Same as `run`, for a program that reads its input.
pub fn run_with(
    command: &mut Command,
    input: Stdio,
    on_line: &mut dyn FnMut(String),
    stop: &Stop,
    timeout: Duration,
) -> io::Result<Ended> {
    let mut child = command
        .stdin(input)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()?;
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    let (group, ended) = (group(&child), Stop::default());
    thread::scope(|scope| {
        let errors = scope.spawn(|| read_all(stderr));
        let killed = scope.spawn(|| watch(group, stop, &ended, timeout));
        let read = stdout.map_or(Ok(()), |stdout| each_line(stdout, on_line));
        let status = child.wait();
        ended.set();
        let killed = killed.join().unwrap_or(false);
        let errors = errors.join().unwrap_or_default();
        read?;
        let code = status?.code().filter(|_| !killed);
        Ok(Ended {
            code,
            errors: tail(&errors, ERRORS_KEPT).to_owned(),
        })
    })
}

/// The group a program leads, so that what it started ends with it.
fn group(child: &Child) -> Option<Pid> {
    i32::try_from(child.id()).ok().and_then(Pid::from_raw)
}

/// Ends the group when asked or when time is over. True when it did.
fn watch(group: Option<Pid>, stop: &Stop, ended: &Stop, timeout: Duration) -> bool {
    let started = Instant::now();
    while !ended.wait(PULSE) {
        if stop.is_set() || started.elapsed() >= timeout {
            // An error only means that it just ended by itself.
            let end = |signal| group.map(|group| kill_process_group(group, signal));
            let _ = end(Signal::TERM);
            ended.wait(GRACE);
            let _ = end(Signal::KILL);
            return true;
        }
    }
    false
}

/// Everything a program writes, whatever the encoding.
fn read_all(from: Option<impl Read>) -> String {
    let mut bytes = Vec::new();
    if let Some(mut from) = from {
        // What was read before an error still helps.
        let _ = from.read_to_end(&mut bytes);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Hands over the lines of a program as they come.
fn each_line(from: impl Read, on_line: &mut dyn FnMut(String)) -> io::Result<()> {
    let (mut reader, mut line) = (BufReader::new(from), Vec::new());
    while reader.read_until(b'\n', &mut line)? > 0 {
        on_line(String::from_utf8_lossy(&line).into_owned());
        line.clear();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bash(script: &str, stop: &Stop, timeout: Duration) -> (Ended, Vec<String>) {
        let mut lines = Vec::new();
        let mut command = Command::new("bash");
        let ended = run(
            command.args(["-c", script]),
            &mut |line| lines.push(line),
            stop,
            timeout,
        )
        .unwrap();
        (ended, lines)
    }

    const LONG: Duration = Duration::from_secs(30);

    #[test]
    fn lines_code_and_errors_come_back() {
        let (ended, lines) = bash(
            "echo one; printf two; echo bad >&2; exit 3",
            &Stop::default(),
            LONG,
        );
        assert_eq!(
            ended,
            Ended {
                code: Some(3),
                errors: "bad\n".into()
            }
        );
        assert_eq!(lines, ["one\n", "two"]);
    }

    #[test]
    fn a_stop_ends_what_it_started_too() {
        let stop = Stop::default();
        stop.set();
        let started = Instant::now();
        assert_eq!(bash("sleep 60 & wait", &stop, LONG).0.code, None);
        assert_eq!(
            bash("sleep 60", &Stop::default(), Duration::from_millis(50))
                .0
                .code,
            None
        );
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_missing_program_is_an_error() {
        let mut command = Command::new("/no/such/program");
        assert!(run(&mut command, &mut |_| (), &Stop::default(), LONG).is_err());
    }
}
