//! The machine of the user, outside of the sandbox: what the agent asks to run there, and their terminals.
//!
//! The agent asks, the user decides. What asks is in the sandbox, with what the agent runs, and is not trusted: only
//! the page, which has the key, gives a word.

pub mod explorer;
mod fence;
pub mod servers;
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
use fennec_core::machine::{Errand, Leave, Word, is_by_hand, is_plain, outside, shape};
use fennec_core::servers::{Recipe, unstyled};
use fennec_core::text::tail;
use fennec_core::view::servers::Run;
use fennec_engine::protocol::Returned;
use serde_json::{Map, Value};

use crate::engine::process::{self, Ended};
use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::live;
use crate::machine::fence::Fence;
use crate::machine::servers::Runs;
use crate::machine::terminal::Terminals;
use crate::mcp::failed;
use crate::review::filing;
use crate::stop::Stop;
use crate::store::lock;

/// How long the word of the user is waited for. A turn has a limit too: the agent must have time to go on without it.
const PATIENCE: Duration = Duration::from_secs(15 * 60);
/// Longest command.
const LONGEST: Duration = Duration::from_secs(10 * 60);
/// How long the address of a server the agent started is waited for.
const BOOT: Duration = Duration::from_secs(15);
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
    /// The servers that were started.
    pub servers: Runs,
}

/// A command that waits.
struct Waiting {
    /// The command.
    errand: Errand,
    /// Hears the word.
    hears: Sender<Word>,
}

/// Runs what the agent asks for, once the user allowed it. One that is `bound` to read is never left to the fence, which
/// lets the folder be changed. `printed` hears the end of what it prints.
pub fn call(
    app: &Fennec,
    id: &str,
    args: &Map<String, Value>,
    bound: bool,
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
    if !text("server").trim().is_empty() {
        return serve(app, &c, args, stop);
    }
    let command = outside(asked, &app.store.copies(id).work().to_string_lossy());
    let mut errand = Errand {
        number: app.machine.last.fetch_add(1, Ordering::Relaxed),
        why: text("why").trim().into(),
        by_hand: is_by_hand(&command),
        repeats: repeats(app, &c, &command),
        programs: programs(app, &c, &command, bound),
        all: !is_by_hand(&command),
        fences: !bound && !c.fenced && !is_by_hand(&command),
        server: String::new(),
        command,
    };
    let command = errand.command.clone();
    // What it changed in their folder. When it cannot come now, it comes with the next message.
    let refresh = || drop(app.store.copies(id).refresh(c.source.as_deref()));
    let known = !errand.by_hand
        && (c.all
            || (errand.repeats && c.allowed.contains(&command))
            || shape(&command).is_some_and(|one| c.programs.contains(&one)));
    let beyond = args.get("beyond").and_then(Value::as_bool) == Some(true);
    if c.fenced && !bound && !known && !beyond && !errand.by_hand {
        match behind_fence(app, &c, &command, stop, printed) {
            Ok(gave) => {
                refresh();
                return gave;
            }
            // It did not run: the user decides, and knows why they are asked.
            Err(error) => errand.why = format!("{} (no fence: {error})", errand.why),
        }
    }
    let word = if known {
        Some(Word::Session)
    } else {
        ask(app, &c, errand, stop)
    };
    match word {
        Some(Word::Run | Word::Session | Word::Programs | Word::All | Word::Fence) => {
            run(&mut alone(&command, &folder(app, &c)), stop, printed)
                .inspect(|_| refresh())
                .map(|(gave, _)| gave)
                .unwrap_or_else(|error| failed(format!("The command cannot be run: {error}.")))
        }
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

/// Starts the server the agent asks for, once the user allowed it, and keeps it with the project. It is always asked: what
/// runs then goes on.
fn serve(app: &Fennec, c: &Conversation, args: &Map<String, Value>, stop: &Stop) -> Returned {
    let text = |name| args.get(name).and_then(Value::as_str).unwrap_or_default();
    let Some(project) = c.source.as_deref() else {
        return failed("A server belongs to a folder, and this session has none.".into());
    };
    let recipe = Recipe {
        name: text("server").into(),
        command: text("command").into(),
        ..Recipe::default()
    };
    let recipe = match recipe.checked() {
        Ok(recipe) => recipe,
        Err(why) => return failed(format!("Not asked: {why}.")),
    };
    let work = app.store.copies(&c.id).work();
    if outside(&recipe.command, &work.to_string_lossy()) != recipe.command {
        return failed(
            "A server runs from the folder of the user, which has no /work. To show what is in your copy, write a \
             `preview.sh`."
                .into(),
        );
    }
    let errand = Errand {
        number: app.machine.last.fetch_add(1, Ordering::Relaxed),
        why: text("why").trim().into(),
        command: recipe.command.clone(),
        server: recipe.name.clone(),
        by_hand: false,
        repeats: false,
        programs: false,
        all: false,
        fences: false,
    };
    match ask(app, c, errand, stop) {
        Some(Word::Run) => {}
        None => {
            return failed(
                "The user did not answer. End your turn, and say how to start it.".into(),
            );
        }
        Some(_) => return failed("The user refused. Do not ask for it again.".into()),
    }
    let started = app
        .servers
        .change(|servers| Ok(servers.keep(project, recipe)?))
        .and_then(|id| app.machine.servers.start(app, project, id).map(|()| id));
    match started {
        Ok(id) => booted(app, id, stop),
        Err(error) => failed(format!("It was not started: {error}.")),
    }
}

/// How a server that was just started does, once it says where it answers, ends, or takes too long.
fn booted(app: &Fennec, id: u64, stop: &Stop) -> Returned {
    let started = Instant::now();
    let waits = || app.machine.servers.look(id).0 == Run::On(String::new());
    while waits() && started.elapsed() < BOOT && !stop.is_set() {
        std::thread::sleep(PULSE);
    }
    let (ending, exit) = match app.machine.servers.look(id).0 {
        Run::On(address) if address.is_empty() => {
            ("[it runs, and gave no address yet]".into(), None)
        }
        Run::On(address) => (format!("[it runs at {address}]"), None),
        Run::Over(code) => (
            format!("[it ended, exit code {code}]"),
            i32::try_from(code).ok(),
        ),
        Run::Off | Run::Ending => ("[the user stopped it]".into(), None),
    };
    let shown = app.machine.servers.terminal(id);
    let shown = shown.map_or_else(
        |_| String::new(),
        |one| unstyled(&String::from_utf8_lossy(&one.look().0)),
    );
    Returned {
        text: format!("{}\n{ending}", tail(shown.trim(), SHOWN))
            .trim_start()
            .into(),
        exit,
        ..Returned::default()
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
        Word::Run | Word::Session | Word::Programs | Word::All | Word::Fence if errand.by_hand => {
            return Err(ApiError::invalid(
                "it asks for a password: run it in the terminal",
            ));
        }
        Word::Terminal | Word::Programs | Word::All | Word::Fence if !errand.server.is_empty() => {
            return Err(ApiError::invalid("a server is started or refused"));
        }
        Word::Session if !errand.repeats => {
            return Err(ApiError::invalid("it can only be allowed once"));
        }
        Word::Programs if !errand.programs => {
            return Err(ApiError::invalid(
                "its arguments can hide a program: it can only be allowed once",
            ));
        }
        Word::All if !errand.all => {
            return Err(ApiError::invalid("every command is asked, for this one"));
        }
        // When the terminal is busy, the command still waits.
        Word::Terminal => app.machine.terminals.run(app, id, &errand.command)?,
        Word::Session => app.store.note(id, |c| {
            c.allowed.insert(errand.command.clone());
            Ok(())
        })?,
        Word::Programs => {
            let Some(shape) = shape(&errand.command) else {
                return Err(ApiError::invalid("its arguments can hide a program"));
            };
            app.store.note(id, |c| {
                c.programs.insert(shape);
                Ok(())
            })?;
        }
        Word::All => app.store.note(id, |c| {
            c.all = true;
            Ok(())
        })?,
        Word::Fence => leave(app, id, Leave::Fenced)?,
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

/// Keeps who gives the word for the commands of a session. When it is the user again, it is for all of them.
pub fn leave(app: &Fennec, id: &str, leave: Leave) -> Result<()> {
    app.store.note(id, |c| {
        if c.is_work() {
            return Err(ApiError::invalid("a work of the factory runs nothing here"));
        }
        c.fenced = leave == Leave::Fenced;
        if !c.fenced {
            c.allowed.clear();
            c.programs.clear();
            c.all = false;
        }
        Ok(())
    })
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

/// Whether the command can be allowed by its programs, whatever their arguments. As `repeats`, not when the
/// agent can change what a program runs meanwhile: a file of its copy, or of the folder when its files go
/// there by themselves. Never for a reader bound to read, and never when an argument can hide a program.
fn programs(app: &Fennec, c: &Conversation, command: &str, bound: bool) -> bool {
    let files_wait = matches!(filing::of(app, c), None | Some(Filing::Ask));
    files_wait
        && !bound
        && !command.contains(&c.id)
        && !is_by_hand(command)
        && shape(command).is_some()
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

/// Runs a command without a word of the user, where it can do no harm. An error means that it did not run.
fn behind_fence(
    app: &Fennec,
    c: &Conversation,
    command: &str,
    stop: &Stop,
    printed: &mut dyn FnMut(String),
) -> std::io::Result<Returned> {
    let work = app.store.copies(&c.id).work();
    let folder = folder(app, c);
    let mut fence = Fence::around(&folder, &app.config.home, &app.config.data, &work)?;
    let (mut gave, errors) = run(fence.command(command), stop, printed)?;
    if !errors.trim().is_empty() {
        return Err(std::io::Error::other(errors.trim().to_owned()));
    }
    gave.text += "\n[fenced: this ran without network, services nor processes of the machine; secrets and settings are \
                  hidden, and only the folder of the session can be written, not its .git. When that blocked it, or made \
                  what it says wrong (`docker`, `ps`, `df`…), do not conclude: call this tool again now with the same \
                  command and `beyond` true. The user then decides.]";
    match fence.put_aside() {
        Ok(taken) if taken.is_empty() => {}
        Ok(taken) => {
            let taken: Vec<_> = taken.iter().map(|path| path.to_string_lossy()).collect();
            gave.text += &format!(
                "\n[renamed to .held, because it runs or is obeyed by itself: {}. Tell the user]",
                taken.join(", ")
            );
        }
        Err(error) => {
            gave.text += &format!(
                "\n[what it left in the folder could not be looked through: {error}. Tell the user]"
            );
        }
    }
    Ok(gave)
}

/// A command with the rights of the user.
fn alone(command: &str, folder: &Path) -> Command {
    let mut alone = Command::new("bash");
    alone.args(["-c", ALONE, command]).current_dir(folder);
    alone
}

/// Runs what the user typed themselves, in the folder of their session. Gives what it printed, and its exit code: `None`
/// when it was stopped.
pub fn typed(
    app: &Fennec,
    c: &Conversation,
    command: &str,
    stop: &Stop,
    printed: &mut dyn FnMut(String),
) -> std::io::Result<(String, Option<i32>)> {
    let (output, ended) = gather(&mut alone(command, &folder(app, c)), stop, printed)?;
    Ok((output, ended.code))
}

/// Runs a command to its end for the agent. Gives what it reads, and the complaints of what runs the command.
fn run(
    command: &mut Command,
    stop: &Stop,
    printed: &mut dyn FnMut(String),
) -> std::io::Result<(Returned, String)> {
    let (output, Ended { code, errors }) = gather(command, stop, printed)?;
    let ending = match code {
        Some(0) => "[done]".into(),
        Some(code) => format!("[exit code {code}]"),
        None => format!(
            "[stopped, after {} minutes at most]",
            LONGEST.as_secs() / 60
        ),
    };
    let gave = Returned {
        text: format!("{}\n{ending}", output.trim_end())
            .trim_start()
            .into(),
        exit: code,
        ..Returned::default()
    };
    Ok((gave, errors))
}

/// Runs a command to its end. Gives the end of what it printed, and how it ended.
// ponytail: what it leaves in the background keeps it running to its limit, the agent is told not to.
fn gather(
    command: &mut Command,
    stop: &Stop,
    printed: &mut dyn FnMut(String),
) -> std::io::Result<(String, Ended)> {
    let mut output = String::new();
    let mut keep = |line: String| {
        output.push_str(&line);
        if output.len() > 2 * KEPT {
            output = tail(&output, KEPT).to_owned();
        }
        printed(tail(&output, SHOWN).to_owned());
    };
    let ended = process::run(command, &mut keep, stop, LONGEST)?;
    Ok((output, ended))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs a command, and gives what it printed on the way too.
    fn ran(command: &str, stop: &Stop) -> (Returned, Vec<String>) {
        let mut heard = Vec::new();
        let mut hear = |text| heard.push(text);
        let (gave, _) = run(&mut alone(command, Path::new("/tmp")), stop, &mut hear).unwrap();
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
