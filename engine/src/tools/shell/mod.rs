//! Runs a command.

pub mod output;
mod record;

use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use fennec_core::step::{Detail, Form, Gave, Shot};
use rustix::process::{Pid, Signal, kill_process_group};
use serde_json::{Value, json};

use crate::tools::args::Args;
use crate::tools::shell::record::Record;
use crate::tools::{Output, Tool, files, shot};

/// Seconds given when none are asked.
const USUAL: usize = 120;
/// Most seconds given.
const LONGEST: usize = 900;
/// Time between two looks at a command, at most.
const PULSE: Duration = Duration::from_millis(100);
/// Time between two looks at what it prints.
const ECHO: Duration = Duration::from_millis(200);
/// Bytes of what it prints told while it runs.
const LAST: u64 = 4_000;
/// How `look` says where the picture of a page is.
const LOOKED: &str = "Picture: /tmp/look-";
/// Bytes after which a command that prints without end is stopped.
const FLOOD: u64 = if cfg!(test) { 1_000_000 } else { 100_000_000 };

/// The tool.
pub struct Shell {
    /// The folder of the work.
    work: PathBuf,
    /// Where outputs are kept.
    outputs: PathBuf,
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
        }
    }

    /// Runs a command to its end. What it prints goes in the file `output`, and `printed` hears the end of it.
    fn execute(
        &self,
        command: &str,
        output: &Path,
        longest: Duration,
        printed: &mut dyn FnMut(String),
    ) -> io::Result<Ended> {
        let (record, writer) = Record::start(output, FLOOD)?;
        let mut child = Command::new("bash")
            .args(["-c", command])
            .current_dir(&self.work)
            .stdin(Stdio::null())
            .stdout(writer.try_clone()?)
            .stderr(writer)
            .process_group(0)
            .spawn()?;
        let started = Instant::now();
        let mut pulse = Duration::from_millis(2);
        let (mut told, mut told_at) = (0, started);
        let ended = loop {
            if let Some(status) = child.try_wait()? {
                break Ended::Alone(ExitStatus::code(&status));
            }
            let ended = if started.elapsed() >= longest {
                Ended::Late
            } else if record.is_full() {
                Ended::Flooding
            } else {
                thread::sleep(pulse);
                pulse = (pulse * 2).min(PULSE);
                let size = std::fs::metadata(output)?.len();
                if size != told && told_at.elapsed() >= ECHO {
                    printed(output::last(output, LAST)?);
                    (told, told_at) = (size, Instant::now());
                }
                continue;
            };
            kill(&mut child)?;
            break ended;
        };
        record.settle();
        Ok(ended)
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
        self.run_aloud(args, &mut |_| ())
    }

    fn run_aloud(&self, args: &Args, printed: &mut dyn FnMut(String)) -> Result<Output, String> {
        let command = args.text("command")?;
        let seconds = args.count("timeout").unwrap_or(USUAL).clamp(1, LONGEST);
        let file = files::kept(&self.outputs, command, "txt");
        let started = Instant::now();
        let ended = std::fs::create_dir_all(&self.outputs)
            .and_then(|()| {
                let longest = Duration::from_secs(seconds as u64);
                self.execute(command, &file, longest, printed)
            })
            .map_err(|error| format!("The command cannot be run: {error}."))?;
        let printed = std::fs::read(&file).unwrap_or_default();
        let printed = String::from_utf8_lossy(&printed);
        let given = output::cut(&printed, &file);
        if given == printed {
            // The model has it all.
            let _ = std::fs::remove_file(&file);
        }
        let ending = ending(ended, started.elapsed(), seconds);
        let parts = [given.trim_end(), &ending];
        let said = parts.into_iter().filter(|part| !part.is_empty());
        Ok(Output {
            gave: match ended {
                Ended::Alone(code) => Gave::Exit { code },
                Ended::Late | Ended::Flooding => Gave::Cut,
            },
            shown: Some(Detail {
                picture: looked(&printed),
                ..Detail::new(Form::Output, &printed)
            }),
            ..Output::from(said.collect::<Vec<_>>().join("\n"))
        })
    }
}

/// The last picture `look` took, when the command used it.
fn looked(printed: &str) -> Option<Shot> {
    let line = printed
        .lines()
        .rev()
        .find(|line| line.starts_with(LOOKED))?;
    let path = line.split_whitespace().nth(1)?;
    Some(shot("image/png", &files::bytes(Path::new(path)).ok()?))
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
    use crate::tools::testing::{args, run};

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
    fn what_is_printed_is_told_while_it_runs() {
        let work = tempfile::tempdir().unwrap();
        let tool = Shell::new(work.path(), &work.path().join("outputs"));
        let mut told = Vec::new();
        let given =
            args(json!({ "command": "echo one; sleep 0.6; seq 1 2000; sleep 0.6; exit 2" }));
        let output = tool.run_aloud(&given, &mut |text| told.push(text)).unwrap();
        assert_eq!(told[0], "one\n");
        let last = &told[1];
        assert!(told.len() == 2 && last.len() < 4_100 && last.ends_with("\n1999\n2000\n"));
        assert_eq!(output.gave, Gave::Exit { code: Some(2) });
        assert!(output.shown.unwrap().text.starts_with("one\n1\n"));
    }

    #[test]
    fn the_page_that_was_looked_at_is_shown() {
        let picture = tempfile::Builder::new()
            .prefix("look-")
            .suffix(".png")
            .tempfile_in("/tmp")
            .unwrap();
        std::fs::write(&picture, "fox").unwrap();
        let printed = format!(
            "Title: a\nPicture: {} (open it)\n",
            picture.path().display()
        );
        assert_eq!(looked(&printed).unwrap().data, "Zm94");
        assert_eq!(looked("Picture: /etc/hostname (open it)"), None);
    }

    #[test]
    fn a_command_that_opens_its_output_again_loses_nothing() {
        let said = shell(
            "echo one; echo two >/dev/stderr; echo three | tee /dev/stderr",
            9,
        );
        assert_eq!(said, "one\ntwo\nthree\nthree\n[done]");
    }

    #[test]
    fn a_long_output_is_kept_until_the_same_command_runs_again() {
        let work = tempfile::tempdir().unwrap();
        let outputs = work.path().join("outputs");
        let tool = Shell::new(work.path(), &outputs);
        let long = |last| run(&tool, json!({ "command": format!("seq 1 {last}") })).unwrap();
        assert_eq!(
            long(20_000),
            long(20_000),
            "a model that repeats itself is seen"
        );
        assert_ne!(long(20_000), long(30_000));
        assert_eq!(long(3), "1\n2\n3\n[done]");
        let kept = outputs
            .read_dir()
            .unwrap()
            .flatten()
            .map(|file| file.path());
        let mut lines: Vec<_> = kept
            .map(|file| std::fs::read_to_string(file).unwrap().lines().count())
            .collect();
        lines.sort_unstable();
        assert_eq!(lines, [20_000, 30_000]);
    }

    #[test]
    fn a_command_that_never_stops_printing_is_stopped() {
        assert!(shell("yes", 60).ends_with("[Stopped: it printed too much.]"));
        assert!(shell("yes & echo started", 9).ends_with("[done]"));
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
