//! The machine of the user, outside of the sandbox: what the agent asks to run there, and their terminals.
//!
//! The agent asks, the user decides. What asks is in the sandbox, with what the agent runs, and is not trusted: only
//! the page, which has the key, gives a word.

pub mod explorer;
pub mod terminal;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use fennec_core::conversation::{Conversation, Refused};
use fennec_core::filing::Filing;
use fennec_core::machine::{Errand, Word, is_by_hand, is_plain, outside};
use fennec_core::text::tail;
use fennec_engine::protocol::Returned;
use serde_json::{Map, Value};

use crate::engine::process::{self, Ended};
use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::live;
use crate::machine::terminal::Terminals;
use crate::mcp::failed;
use crate::review::filing;
use crate::stop::Stop;
use crate::store::lock;

/// How long the word of the user is waited for. A turn has a limit too: the agent must have time to go on without it.
const PATIENCE: Duration = Duration::from_secs(15 * 60);
/// Longest command.
const LONGEST: Duration = Duration::from_secs(10 * 60);
/// How often a stop is looked for.
const PULSE: Duration = Duration::from_millis(100);
/// Bytes of what a command prints that are kept, its end.
const KEPT: usize = 1_000_000;
/// Bytes of it shown while it runs.
const SHOWN: usize = 4_000;
/// Runs the command it is given in a session of its own: without a terminal, a password is refused at once instead of
/// being asked where nobody looks. All it started ends with it when it is stopped.
const ALONE: &str =
    r#"trap 'kill -- -$!; sleep 1; kill -9 -- -$!' TERM; setsid bash -c "$0" 2>&1 & wait $!"#;

/// What waits for the word of the user, and their terminals.
#[derive(Default)]
pub struct Machine {
    /// The command each conversation waits for.
    waiting: Mutex<HashMap<String, Waiting>>,
    /// The number of the last one.
    last: AtomicU64,
    /// The terminals.
    pub terminals: Terminals,
}

/// A command that waits.
struct Waiting {
    /// The command.
    errand: Errand,
    /// Hears the word.
    hears: Sender<Word>,
}

/// Runs what the agent asks for, once the user allowed it. `printed` hears the end of what it prints.
pub fn call(
    app: &Fennec,
    id: &str,
    args: &Map<String, Value>,
    stop: &Stop,
    printed: &mut dyn FnMut(String),
) -> Returned {
    let text = |name| args.get(name).and_then(Value::as_str).unwrap_or_default();
    let asked = text("command").trim();
    if asked.is_empty() || !is_plain(asked) {
        return failed("`command` must be a text, without control characters.".into());
    }
    let Ok(c) = app.store.get(id) else {
        return failed("This session is gone.".into());
    };
    let command = outside(asked, &app.store.copies(id).work().to_string_lossy());
    let errand = Errand {
        number: app.machine.last.fetch_add(1, Ordering::Relaxed),
        why: text("why").trim().into(),
        by_hand: is_by_hand(&command),
        repeats: repeats(app, &c, &command),
        command,
    };
    let command = errand.command.clone();
    let word = if errand.repeats && c.allowed.contains(&command) {
        Some(Word::Session)
    } else {
        ask(app, &c, errand, stop)
    };
    match word {
        Some(Word::Run | Word::Session) => run(&command, &folder(app, &c), stop, printed)
            .inspect(|_| {
                // What it changed in their folder. When it cannot come now, it comes with the next message.
                let _ = app.store.copies(id).refresh(c.source.as_deref());
            })
            .unwrap_or_else(|error| failed(format!("The command cannot be run: {error}."))),
        Some(Word::Terminal) => Returned {
            text: "The user runs it in a terminal of theirs. You do not see what it gives: end your turn, and say in a \
                   sentence what they should tell you once it is over."
                .into(),
            ..Returned::default()
        },
        Some(Word::Refuse) => failed(
            "The user refused. Do not ask for it again, nor for another way to do the same: go on without it, or say \
             what cannot be done."
                .into(),
        ),
        None => failed(
            "The user did not answer. End your turn: give the command in a ```bash block, they can run it later."
                .into(),
        ),
    }
}

/// Gives the word of the user for the command of this number.
pub fn answer(app: &Fennec, id: &str, number: u64, word: Word) -> Result<()> {
    let gone = || Refused("this command does not wait any more");
    let here = |one: &&Waiting| one.errand.number == number;
    let errand = lock(&app.machine.waiting)
        .get(id)
        .filter(here)
        .map(|one| one.errand.clone())
        .ok_or_else(gone)?;
    match word {
        Word::Run | Word::Session if errand.by_hand => {
            return Err(ApiError::invalid(
                "it asks for a password: run it in the terminal",
            ));
        }
        Word::Session if !errand.repeats => {
            return Err(ApiError::invalid("it can only be allowed once"));
        }
        // When the terminal is busy, the command still waits.
        Word::Terminal => app.machine.terminals.run(app, id, &errand.command)?,
        Word::Session => app.store.note(id, |c| {
            c.allowed.insert(errand.command.clone());
            Ok(())
        })?,
        Word::Run | Word::Refuse => {}
    }
    let mut waiting = lock(&app.machine.waiting);
    waiting.get(id).filter(here).ok_or_else(gone)?;
    if let Some(one) = waiting.remove(id) {
        app.lives.asks(id, None);
        // Nobody hears it when the turn was stopped just now.
        let _ = one.hears.send(word);
    }
    Ok(())
}

/// The folder commands start in: the one of the session, else the home.
pub fn folder(app: &Fennec, c: &Conversation) -> PathBuf {
    let source = c.source.as_ref().map(PathBuf::from);
    source
        .filter(|source| source.is_dir())
        .unwrap_or_else(|| app.config.home.clone())
}

/// Whether the same command can run again without a word. Not when the agent can change what it runs meanwhile: a file
/// of its copy, or of the folder when its files go there by themselves.
fn repeats(app: &Fennec, c: &Conversation, command: &str) -> bool {
    let files_wait = matches!(filing::of(app, c), None | Some(Filing::Ask));
    files_wait && !command.contains(&c.id) && !is_by_hand(command)
}

/// Asks the user, and waits for their word. `None` when they gave none, or when the turn is stopped.
fn ask(app: &Fennec, c: &Conversation, errand: Errand, stop: &Stop) -> Option<Word> {
    let (hears, word) = channel();
    let waiting = Waiting {
        errand: errand.clone(),
        hears,
    };
    lock(&app.machine.waiting).insert(c.id.clone(), waiting);
    app.lives.asks(&c.id, Some(errand));
    live::tell(app, &c.id);
    app.store.events.wants(&c.id, &c.title);
    let word = wait(&word, stop);
    lock(&app.machine.waiting).remove(&c.id);
    app.lives.asks(&c.id, None);
    live::tell(app, &c.id);
    word
}

/// Waits for a word, a stop, or the end of patience.
fn wait(word: &Receiver<Word>, stop: &Stop) -> Option<Word> {
    let started = Instant::now();
    while !stop.is_set() && started.elapsed() < PATIENCE {
        match word.recv_timeout(PULSE) {
            Ok(word) => return Some(word),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return None,
        }
    }
    None
}

/// Runs a command with the rights of the user, to its end.
// ponytail: what it leaves in the background keeps it running to its limit, the agent is told not to.
fn run(
    command: &str,
    folder: &Path,
    stop: &Stop,
    printed: &mut dyn FnMut(String),
) -> std::io::Result<Returned> {
    let mut output = String::new();
    let mut keep = |line: String| {
        output.push_str(&line);
        if output.len() > 2 * KEPT {
            output = tail(&output, KEPT).to_owned();
        }
        printed(tail(&output, SHOWN).to_owned());
    };
    let mut alone = Command::new("bash");
    alone.args(["-c", ALONE, command]).current_dir(folder);
    let Ended { code, .. } = process::run(&mut alone, &mut keep, stop, LONGEST)?;
    let ending = match code {
        Some(0) => "[done]".into(),
        Some(code) => format!("[exit code {code}]"),
        None => format!(
            "[stopped, after {} minutes at most]",
            LONGEST.as_secs() / 60
        ),
    };
    Ok(Returned {
        text: format!("{}\n{ending}", output.trim_end())
            .trim_start()
            .into(),
        exit: code,
        ..Returned::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs a command, and gives what it printed on the way too.
    fn ran(command: &str, stop: &Stop) -> (Returned, Vec<String>) {
        let mut heard = Vec::new();
        let mut hear = |text| heard.push(text);
        let gave = run(command, Path::new("/tmp"), stop, &mut hear).unwrap();
        (gave, heard)
    }

    #[test]
    fn a_command_gives_all_it_prints_and_how_it_ended() {
        let (gave, heard) = ran("pwd; echo bad >&2; exit 3", &Stop::default());
        assert_eq!(gave.text, "/tmp\nbad\n[exit code 3]");
        assert_eq!((gave.exit, gave.failed), (Some(3), false));
        assert_eq!(heard, ["/tmp\n", "/tmp\nbad\n"]);
    }

    #[test]
    fn a_command_has_no_terminal_and_nothing_to_read() {
        let (gave, _) = ran(
            "cat; (: < /dev/tty) 2>/dev/null || echo none",
            &Stop::default(),
        );
        assert_eq!(gave.text, "none\n[done]");
    }

    #[test]
    fn a_stop_ends_all_that_was_started() {
        let (stop, started) = (Stop::default(), Instant::now());
        let other = stop.clone();
        let ends = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            other.set();
        });
        let (gave, _) = ran("trap '' TERM; sleep 60 & sleep 60", &stop);
        ends.join().unwrap();
        assert!(gave.exit.is_none() && gave.text.starts_with("[stopped"));
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
