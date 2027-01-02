//! A terminal of the user, one by session. It lives on while no page looks at it, until its shell ends.
//!
//! What it shows is only kept in memory, for a page that comes back. What is typed is kept nowhere.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use axum::body::Bytes;
use fennec_core::machine::{is_plain, outside, typed};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use rustix::process::{Pid, Signal, kill_process_group};
use tokio::sync::broadcast::{self, Receiver};

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::machine::folder;
use crate::store::lock;

/// Bytes of what it showed that are kept.
const KEPT: usize = 256 * 1024;
/// Pieces a slow page can be late by. One that misses some is shown everything again.
const BACKLOG: usize = 1024;
/// How long a shell can take to be ready.
const PATIENCE: Duration = Duration::from_secs(5);
/// Time between two looks at it.
const PULSE: Duration = Duration::from_millis(30);
/// What bash writes when it waits for a command, and when it has one: it takes pastes only in between.
const PROMPT: [&[u8]; 2] = [b"\x1b[?2004h", b"\x1b[?2004l"];
/// What drops a line that was started, then what is around a paste, then the key that runs it.
const PASTE: [&str; 2] = ["\x05\x15\x1b[200~", "\x1b[201~\r"];

/// A terminal that was started, or why not.
pub type Started = std::result::Result<Arc<Terminal>, Box<dyn std::error::Error + Send + Sync>>;

/// The terminals, by conversation or by agent.
#[derive(Default)]
pub struct Terminals(Mutex<HashMap<String, Arc<Terminal>>>);

/// One of them.
pub struct Terminal {
    /// What is typed goes there.
    keys: Mutex<Box<dyn Write + Send>>,
    /// The terminal itself.
    master: Mutex<Box<dyn MasterPty + Send>>,
    /// Ends the shell.
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    /// The shell.
    shell: Option<u32>,
    /// What it shows.
    shown: Mutex<Shown>,
    /// Tells the pages what comes. An empty piece is the end of it.
    news: broadcast::Sender<Bytes>,
}

/// What a terminal shows.
#[derive(Debug, Default)]
struct Shown {
    /// The end of what was written.
    bytes: Vec<u8>,
    /// The shell waits for a command.
    ready: bool,
    /// The shell ended.
    over: bool,
    /// How it ended.
    code: u32,
}

impl Shown {
    /// Takes what was just written.
    fn add(&mut self, piece: &[u8]) {
        self.bytes.extend_from_slice(piece);
        // A mark can be cut in two pieces.
        let fresh = self
            .bytes
            .len()
            .saturating_sub(piece.len() + PROMPT[0].len() - 1);
        let fresh = &self.bytes[fresh..];
        let last = |mark: &[u8]| fresh.windows(mark.len()).rposition(|part| part == mark);
        let (waits, has) = (last(PROMPT[0]), last(PROMPT[1]));
        if waits.or(has).is_some() {
            self.ready = waits > has;
        }
        if self.bytes.len() > 2 * KEPT {
            // From the start of a line: a mark or a letter cut in two would show.
            let from = self.bytes.len() - KEPT;
            let line = self.bytes[from..].iter().position(|byte| *byte == b'\n');
            self.bytes.drain(..from + line.map_or(0, |line| line + 1));
        }
    }
}

impl Terminals {
    /// The terminal of a session, started when there is none.
    pub fn open(&self, app: &Fennec, id: &str) -> Result<Arc<Terminal>> {
        let c = app.store.get(id)?;
        if c.is_work() {
            return Err(ApiError::invalid("a work of the factory has no terminal"));
        }
        let (events, of) = (app.store.events.clone(), id.to_owned());
        // A command can change what the page says of the folder: a push, for one.
        let back = move || events.touched(&of);
        self.at(id, || Terminal::start(&folder(app, &c), None, back))
    }

    /// The terminal where the user logs in to an agent, or out of it. It ends with that.
    pub fn door(&self, app: &Fennec, agent: &str, comes_in: bool) -> Result<Arc<Terminal>> {
        let command = app.engine.door(agent, comes_in);
        let command = command.ok_or_else(|| ApiError::missing("this agent is not installed"))?;
        // What went wrong can be read before it closes.
        let command = format!("{command} || read -rsn1 -p 'Press a key to close.'");
        let name = format!("{agent} {comes_in}");
        self.at(&name, || {
            Terminal::start(&app.config.home, Some(&command), || ())
        })
    }

    /// The terminal of this name, started when there is none.
    fn at(&self, name: &str, start: impl FnOnce() -> Started) -> Result<Arc<Terminal>> {
        let mut all = lock(&self.0);
        if let Some(open) = all.get(name).filter(|one| !lock(&one.shown).over) {
            return Ok(Arc::clone(open));
        }
        let terminal = start()
            .map_err(|error| ApiError::new(500, format!("no terminal can be opened: {error}")))?;
        all.insert(name.into(), Arc::clone(&terminal));
        Ok(terminal)
    }

    /// Runs a command, or a block of the chat, in the terminal of a session.
    pub fn run(&self, app: &Fennec, id: &str, block: &str) -> Result<()> {
        let command = outside(
            &typed(block),
            &app.store.copies(id).work().to_string_lossy(),
        );
        if command.is_empty() || !is_plain(&command) {
            return Err(ApiError::invalid(
                "this is no command: it is empty, or holds characters that do not show",
            ));
        }
        self.open(app, id)?.run(&command)
    }

    /// Ends the terminal of a session.
    pub fn end(&self, id: &str) {
        if let Some(terminal) = lock(&self.0).remove(id) {
            // An error only means that it just ended by itself.
            let _ = lock(&terminal.killer).kill();
        }
    }
}

impl Terminal {
    /// Starts a shell in a folder, or only a command. `back` is called each time the shell waits for a command again.
    pub fn start(
        folder: &Path,
        command: Option<&str>,
        back: impl Fn() + Send + 'static,
    ) -> Started {
        let pair = native_pty_system().openpty(PtySize {
            rows: 30,
            cols: 100,
            ..PtySize::default()
        })?;
        // The blocks of the chat are written for bash, whatever the shell of the user is.
        let mut bash = CommandBuilder::new("bash");
        if let Some(command) = command {
            bash.args(["-c", command]);
        }
        bash.cwd(folder);
        bash.env("TERM", "xterm-256color");
        let mut child = pair.slave.spawn_command(bash)?;
        let mut output = pair.master.try_clone_reader()?;
        let terminal = Arc::new(Self {
            keys: Mutex::new(pair.master.take_writer()?),
            killer: Mutex::new(child.clone_killer()),
            shell: child.process_id(),
            master: Mutex::new(pair.master),
            shown: Mutex::default(),
            news: broadcast::channel(BACKLOG).0,
        });
        let own = Arc::clone(&terminal);
        thread::spawn(move || {
            let mut piece = [0; 8192];
            // An error is how it ends on Linux.
            while let Ok(read @ 1..) = output.read(&mut piece) {
                let mut shown = lock(&own.shown);
                let was = shown.ready;
                shown.add(&piece[..read]);
                // Under the lock: who starts to look has either seen it or hears it. An error: nobody looks.
                let _ = own.news.send(Bytes::copy_from_slice(&piece[..read]));
                let is_back = shown.ready && !was;
                drop(shown);
                if is_back {
                    back();
                }
            }
            let code = child.wait().map_or(1, |status| status.exit_code());
            {
                let mut shown = lock(&own.shown);
                (shown.over, shown.code) = (true, code);
            }
            let _ = own.news.send(Bytes::new());
        });
        Ok(terminal)
    }

    /// What it shows now, and what tells the rest.
    pub fn look(&self) -> (Bytes, Receiver<Bytes>) {
        let shown = lock(&self.shown);
        (Bytes::copy_from_slice(&shown.bytes), self.news.subscribe())
    }

    /// Whether its shell ended.
    pub fn is_over(&self) -> bool {
        lock(&self.shown).over
    }

    /// Its exit code, once its shell ended.
    pub fn ended(&self) -> Option<u32> {
        let shown = lock(&self.shown);
        shown.over.then_some(shown.code)
    }

    /// Sends a signal to all that its command started.
    pub fn signal(&self, signal: Signal) {
        let group = self.shell.and_then(|id| i32::try_from(id).ok());
        // Once it is over, its number can be the one of another program.
        if let Some(group) = group.and_then(Pid::from_raw).filter(|_| !self.is_over()) {
            // An error only means that it just ended by itself.
            let _ = kill_process_group(group, signal);
        }
    }

    /// Takes what the user types.
    pub fn press(&self, keys: &[u8]) -> std::io::Result<()> {
        let mut to = lock(&self.keys);
        to.write_all(keys)?;
        to.flush()
    }

    /// Takes the size of the page that shows it.
    pub fn resize(&self, cols: u16, rows: u16) {
        let size = PtySize {
            rows: rows.max(1),
            cols: cols.max(1),
            ..PtySize::default()
        };
        // It is then drawn for another size, nothing worse.
        let _ = lock(&self.master).resize(size);
    }

    /// Types a command and runs it. Refused while something else runs: that would read it, a password prompt for one.
    fn run(&self, command: &str) -> Result<()> {
        // Held to the end: two commands do not mix.
        let mut keys = lock(&self.keys);
        let started = Instant::now();
        while !self.is_ready() {
            if self.is_over() || started.elapsed() >= PATIENCE {
                return Err(ApiError::busy(
                    "the terminal is busy: end what runs there first",
                ));
            }
            thread::sleep(PULSE);
        }
        lock(&self.shown).ready = false;
        let [before, after] = PASTE;
        keys.write_all(format!("{before}{command}{after}").as_bytes())?;
        Ok(keys.flush()?)
    }

    /// Whether the shell itself waits for a command, not a program it runs.
    fn is_ready(&self) -> bool {
        let front = lock(&self.master).process_group_leader();
        let front = front.and_then(|front| u32::try_from(front).ok());
        lock(&self.shown).ready && front.is_some() && front == self.shell
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Waits until a terminal shows something.
    fn shows(terminal: &Terminal, wanted: &str) -> String {
        let started = Instant::now();
        loop {
            let text = String::from_utf8_lossy(&terminal.look().0).into_owned();
            if text.contains(wanted) {
                return text;
            }
            assert!(started.elapsed() < PATIENCE, "still waiting: {text:?}");
            thread::sleep(PULSE);
        }
    }

    #[test]
    fn a_block_runs_in_the_folder_line_after_line() {
        let dir = tempfile::tempdir().unwrap();
        let terminal = Terminal::start(dir.path(), None, || ()).unwrap();
        terminal.press(b"rm -rf half").unwrap();
        terminal.run("A=4\necho \"$A$A\" > here").unwrap();
        terminal.run("echo \"got $(cat here)\"").unwrap();
        shows(&terminal, "got 44");
        assert!(dir.path().join("here").exists());
    }

    #[test]
    fn the_end_of_a_command_is_told() {
        let (tell, told) = std::sync::mpsc::channel();
        let back = move || tell.send(()).unwrap_or_default();
        let terminal = Terminal::start(Path::new("/tmp"), None, back).unwrap();
        told.recv_timeout(PATIENCE).unwrap();
        terminal.run("sleep 0.2; echo $((40+2))").unwrap();
        told.recv_timeout(PATIENCE).unwrap();
        shows(&terminal, "42");
    }

    #[test]
    fn nothing_is_typed_in_a_program_that_reads() {
        let terminal = Terminal::start(Path::new("/tmp"), None, || ()).unwrap();
        terminal
            .run("read -rsp 'pass: ' P; echo; echo \"${#P} long\"")
            .unwrap();
        shows(&terminal, "pass: ");
        assert_eq!(terminal.run("echo no").unwrap_err().status, 409);
        terminal.press(b"s3same\r").unwrap();
        let text = shows(&terminal, "6 long");
        assert!(!text.contains("s3same"), "{text:?}");
    }

    #[test]
    fn the_end_of_the_shell_is_told() {
        let terminal = Terminal::start(Path::new("/tmp"), None, || ()).unwrap();
        let (_, mut news) = terminal.look();
        terminal.run("exit").unwrap();
        while !news.blocking_recv().unwrap().is_empty() {}
        assert!(terminal.is_over());
        assert!(terminal.run("ls").is_err());
    }

    #[test]
    fn a_prompt_is_seen_even_in_two_pieces_and_only_the_end_is_kept() {
        let mut shown = Shown::default();
        shown.add(b"hi \x1b[?20");
        shown.add(b"04h$ ");
        assert!(shown.ready);
        shown.add(b"ls");
        assert!(shown.ready);
        shown.add(b"\x1b[?2004l\r\n");
        assert!(!shown.ready);
        for _ in 0..3 * KEPT / 4 {
            shown.add(b"abc\n");
        }
        assert!(shown.bytes.len() <= 2 * KEPT && shown.bytes.starts_with(b"abc\n"));
    }
}
