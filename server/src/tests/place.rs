//! A whole Fennec on a port of its own, with a home, a folder, and an engine that says what a test wrote.

use std::collections::VecDeque;
use std::fs;
use std::io;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use fennec_core::context::{Kind, Part};
use fennec_core::conversation::{Conversation, Role, Usage};
use fennec_core::factory::team::Team;
use fennec_core::spent::{Line, Spent};
use fennec_core::step::{Detail, Form, Gave};
use fennec_engine::protocol::Report;
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use crate::config::Config;
use crate::engine::agent::Agent;
use crate::engine::sandbox::View;
use crate::engine::{Ask, Checked, Engine, Hear, Reply, process};
use crate::factory::waking;
use crate::fennec::Fennec;
use crate::machine::explorer;
use crate::stop::Stop;
use crate::store::{lock, now};
use crate::tests::models;

/// Longest wait for something that must happen.
const PATIENCE: Duration = Duration::from_secs(15);

/// What is written among the prompts when it is only asked to sum up.
pub const SUM_UP: &str = "(sum up)";
/// What the engine does for one turn, in the folder it is given.
type Turn = Box<dyn FnOnce(&Path, &mut Hear, &Stop) -> Result<String, String> + Send>;

/// What an agent was told of the memory of the user, and the sheets it could read.
type Recall = (String, Vec<String>);

/// An engine that plays a script, and remembers what it was asked.
#[derive(Default)]
pub struct Script {
    /// Turns to come.
    turns: Mutex<VecDeque<Turn>>,
    /// What it was asked.
    prompts: Mutex<Vec<String>>,
    /// Sessions it was asked to go on with.
    sessions: Mutex<Vec<Option<String>>>,
    /// How much of them still held, each time.
    lengths: Mutex<Vec<Option<u64>>>,
    /// What it was told of the past, each time.
    pasts: Mutex<Vec<Option<String>>>,
    /// The instructions of the project it was given, each time.
    guides: Mutex<Vec<Option<String>>>,
    /// The files it was told it does not have, each time.
    large: Mutex<Vec<Vec<String>>>,
    /// The model and the effort of each turn.
    minds: Mutex<Vec<(String, String)>>,
    /// Where it reaches its model, each time.
    doors: Arc<Mutex<Vec<String>>>,
    /// Whether it was given a shell.
    shells: Mutex<Vec<bool>>,
    /// The skills it could read, and whether it was told of them.
    skills: Mutex<Vec<Vec<(String, bool)>>>,
    /// What it was told of the memory of the user, each time, and the sheets it could read.
    memories: Mutex<Vec<Option<Recall>>>,
    /// The tools it was lent, each time.
    lent: Mutex<Vec<Vec<String>>>,
    /// How many tokens its sessions hold, 15 until it is said.
    context: Mutex<Option<u64>>,
    /// The tokens it read and wrote in a conversation, 10 and 5 until it is said.
    spent: Mutex<Option<(u64, u64)>>,
    /// The agents that are programs of their own.
    agents: Mutex<Vec<Agent>>,
    /// The ones that were asked again what they offer.
    looked: Mutex<Vec<String>>,
}

impl Engine for Script {
    fn ask(&self, ask: &Ask<'_>, hear: &mut Hear, stop: &Stop) -> Reply {
        lock(&self.prompts).push(ask.prompt.unwrap_or(SUM_UP).into());
        lock(&self.sessions).push(ask.session.map(Into::into));
        lock(&self.lengths).push(ask.session_length);
        lock(&self.pasts).push(ask.past.map(Into::into));
        lock(&self.guides).push(ask.guide.map(Into::into));
        lock(&self.large).push(ask.large.to_vec());
        lock(&self.shells).push(ask.shell);
        let skills = ask.skills.iter();
        lock(&self.skills).push(skills.map(|one| (one.skill.name.clone(), one.on)).collect());
        lock(&self.memories).push(ask.remembers.map(|one| {
            let files = fs::read_dir(one.sheets)
                .unwrap()
                .map(|file| file.unwrap().path());
            let sheets = files.map(|file| fs::read_to_string(file).unwrap());
            (one.told.into(), sheets.collect())
        }));
        lock(&self.lent).push(ask.lent.iter().map(|one| one.name.clone()).collect());
        lock(&self.minds).push((ask.model.id.clone(), ask.effort.into()));
        lock(&self.doors).push(ask.model.door().into());
        let turn = lock(&self.turns).pop_front();
        hear(Report::Step {
            text: "shell ls".into(),
        });
        hear(Report::Done {
            ms: 5,
            gave: Gave::Exit { code: Some(0) },
            detail: Detail::new(Form::Output, "a.txt"),
        });
        let view = ask.view().unwrap();
        let text = turn.map_or_else(
            || Err("nothing left in the script".into()),
            |turn| turn(view.path(), hear, stop),
        );
        Reply {
            text,
            session: Some(ask.session.unwrap_or("s1").into()),
        }
    }

    fn check(
        &self,
        command: &str,
        work: &Path,
        stop: &Stop,
        timeout: Duration,
    ) -> io::Result<Checked> {
        let (view, mut output) = (View::open(work, true)?, String::new());
        let mut command_line = Command::new("bash");
        command_line.args(["-c", command]).current_dir(view.path());
        let ended = process::run(
            &mut command_line,
            &mut |line| output.push_str(&line),
            stop,
            timeout,
        )?;
        Ok(Checked {
            passed: ended.code == Some(0),
            output,
        })
    }

    fn serve(
        &self,
        work: &Path,
        port: u16,
        on_line: &mut dyn FnMut(String),
        stop: &Stop,
    ) -> io::Result<()> {
        let view = View::open(work, true)?;
        let mut command = Command::new("bash");
        command
            .args(["-c", "exec bash preview.sh 2>&1"])
            .env("PORT", port.to_string())
            .current_dir(view.path());
        process::run(&mut command, on_line, stop, Duration::from_secs(60)).map(drop)
    }

    fn usage(&self, _: &Path, session: Option<&str>) -> Option<Usage> {
        let (input, output) = lock(&self.spent).unwrap_or((10, 5));
        session.map(|_| Usage {
            input,
            output,
            context: lock(&self.context).unwrap_or(15),
            ..Usage::default()
        })
    }

    fn makeup(&self, _: &Path, _: &str, _: Option<u64>) -> Option<Vec<Part>> {
        let part = |kind, weight| Part {
            kind,
            weight,
            count: 1,
            pieces: Vec::new(),
        };
        Some(vec![part(Kind::Messages, 1), part(Kind::Answers, 3)])
    }

    fn session_length(&self, _: &Path, session: Option<&str>) -> Option<u64> {
        // As long as the turns it went through, for a script that is asked by one conversation.
        Some(session.map_or(0, |_| lock(&self.sessions).len() as u64))
    }

    fn agents(&self) -> Vec<Agent> {
        lock(&self.agents).clone()
    }

    fn look_again(&self, agent: &str) {
        lock(&self.looked).push(agent.into());
    }

    fn door(&self, agent: &str, comes_in: bool) -> Option<String> {
        let known = self.agents().iter().any(|one| one.id == agent);
        known.then(|| format!("echo {agent} $(({} + 40)); false", 1 + u8::from(comes_in)))
    }
}

/// Ends the app it shows once dropped, as Fennec does when it leaves: it would outlive the tests.
struct Running(Arc<Fennec>);

impl Deref for Running {
    type Target = Arc<Fennec>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.apps.leave();
    }
}

/// A running Fennec. Everything goes away with it.
pub struct Place {
    /// Holds the home and the data.
    dir: tempfile::TempDir,
    /// Runs the server.
    _runtime: Runtime,
    /// Its engine.
    script: Arc<Script>,
    /// The server itself.
    app: Running,
    /// The server of its model does not answer.
    away: Arc<AtomicBool>,
    /// Where it answers.
    pub port: u16,
}

/// An answer: its status, and its body as JSON or as text.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// HTTP status.
    pub status: u16,
    /// What it holds.
    pub body: Value,
    /// Its headers, in one text.
    pub headers: String,
}

impl Place {
    /// Starts one, with `project/a.txt` in the home.
    pub fn new() -> Self {
        Self::on(Self::home(), None)
    }

    /// Starts one that finds its models at this address.
    pub fn with_models(url: &str) -> Self {
        Self::on(Self::home(), Some(url))
    }

    /// A home that holds a project.
    fn home() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("home/project");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("a.txt"), "one\n").unwrap();
        dir
    }

    /// Stops this one and starts another on the same data.
    pub fn restart(self) -> Self {
        Self::on(self.dir, None)
    }

    /// Starts one on a folder that holds a home, and maybe data. Without models it gets a server with one name.
    fn on(dir: tempfile::TempDir, models: Option<&str>) -> Self {
        let home = dir.path().join("home");
        let (runtime, script) = (Runtime::new().unwrap(), Arc::new(Script::default()));
        let listener = runtime
            .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let away = Arc::new(AtomicBool::new(false));
        let models = models.map(Into::into);
        let models = models.unwrap_or_else(|| models::plain(&runtime, Arc::clone(&away)));
        let config = Config {
            data: dir.path().join("data"),
            port,
            home,
            disks: |home| vec![home.with_file_name("c")],
            servers: Vec::new(),
            usual: vec![models],
            image_model: String::new(),
            context: Some(1),
            path: Vec::new(),
        };
        let app = Fennec::open(config, Arc::clone(&script) as Arc<dyn Engine>).unwrap();
        app.start();
        runtime.spawn(crate::http::serve(Arc::clone(&app), listener));
        Self {
            dir,
            _runtime: runtime,
            script,
            app: Running(app),
            away,
            port,
        }
    }

    /// The key of its page.
    pub fn key(&self) -> &str {
        self.app.key.text()
    }

    /// The user's folder.
    pub fn project(&self) -> PathBuf {
        self.dir.path().join("home/project")
    }

    /// A folder of a conversation: `work`, `base`, `replaced`…
    pub fn copy(&self, id: &str, name: &str) -> PathBuf {
        self.dir.path().join("data").join(id).join(name)
    }

    /// The next turn answers this.
    pub fn says(&self, text: impl Into<String>) {
        let text = text.into();
        self.does(move |_, _| Ok(text));
    }

    /// The next turn does this.
    pub fn does(&self, turn: impl FnOnce(&Path, &Stop) -> Result<String, String> + Send + 'static) {
        self.tells(move |work, _, stop| turn(work, stop));
    }

    /// The next turn does this, and tells what it does.
    pub fn tells(
        &self,
        turn: impl FnOnce(&Path, &mut Hear, &Stop) -> Result<String, String> + Send + 'static,
    ) {
        lock(&self.script.turns).push_back(Box::new(turn));
    }

    /// The next turn writes a file, then answers.
    pub fn writes(&self, path: &'static str, text: &'static str, answer: impl Into<String>) {
        let answer = answer.into();
        self.does(move |work, _| {
            fs::create_dir_all(work.join(path).parent().unwrap()).unwrap();
            fs::write(work.join(path), text).unwrap();
            Ok(answer)
        });
    }

    /// Its sessions hold this many tokens from now on.
    pub fn holds(&self, tokens: u64) {
        *lock(&self.script.context) = Some(tokens);
    }

    /// It read and wrote this many tokens since the start of a conversation, from now on.
    pub fn spends(&self, input: u64, output: u64) {
        *lock(&self.script.spent) = Some((input, output));
    }

    /// What is kept for the project of the test.
    pub fn total(&self) -> Spent {
        self.app
            .ledger
            .totals()
            .of(&self.project().display().to_string())
    }

    /// Every turn that was counted.
    pub fn ledger(&self) -> Vec<Line> {
        self.app.ledger.lines().unwrap()
    }

    /// Changes a conversation, whatever the interface allows.
    pub fn alter(&self, id: &str, change: impl FnOnce(&mut Conversation)) {
        self.app.store.update(id, change).unwrap();
    }

    /// There is an agent that is a program of its own, in the place of the one there was.
    pub fn has_agent(&self, agent: Agent) {
        *lock(&self.script.agents) = vec![agent];
    }

    /// The agents that were asked again what they offer.
    pub fn looked(&self) -> Vec<String> {
        lock(&self.script.looked).clone()
    }

    /// The model answers, or not.
    pub fn model_answers(&self, answers: bool) {
        self.away.store(!answers, Ordering::Relaxed);
    }

    /// Everything the engine was asked.
    pub fn prompts(&self) -> Vec<String> {
        lock(&self.script.prompts).clone()
    }

    /// The sessions it was asked to go on with.
    pub fn sessions(&self) -> Vec<Option<String>> {
        lock(&self.script.sessions).clone()
    }

    /// How much of these sessions still held, each time.
    pub fn lengths(&self) -> Vec<Option<u64>> {
        lock(&self.script.lengths).clone()
    }

    /// What it was told of the past, each time.
    pub fn pasts(&self) -> Vec<Option<String>> {
        lock(&self.script.pasts).clone()
    }

    /// The instructions of the project it was given, each time.
    pub fn guides(&self) -> Vec<Option<String>> {
        lock(&self.script.guides).clone()
    }

    /// The files it was told it does not have, each time.
    pub fn large(&self) -> Vec<Vec<String>> {
        lock(&self.script.large).clone()
    }

    /// The model and the effort of each turn.
    pub fn minds(&self) -> Vec<(String, String)> {
        lock(&self.script.minds).clone()
    }

    /// Where it reaches its model, each time. For a turn to look at while it runs.
    pub fn doors(&self) -> Arc<Mutex<Vec<String>>> {
        Arc::clone(&self.script.doors)
    }

    /// Whether it was given a shell, each time.
    pub fn shells(&self) -> Vec<bool> {
        lock(&self.script.shells).clone()
    }

    /// The skills it could read and whether it was told of them, each time.
    pub fn skills(&self) -> Vec<Vec<(String, bool)>> {
        lock(&self.script.skills).clone()
    }

    /// What it was told of the memory of the user, each time, and the sheets it could read.
    pub fn memories(&self) -> Vec<Option<Recall>> {
        lock(&self.script.memories).clone()
    }

    /// The tools it was lent, each time.
    pub fn lent(&self) -> Vec<Vec<String>> {
        lock(&self.script.lent).clone()
    }

    /// Changes the team of the factory, whatever the interface allows.
    pub fn team<T>(&self, change: impl FnOnce(&mut Team) -> T) -> T {
        self.app.factory.change(|team| Ok(change(team))).unwrap()
    }

    /// Lets the agents wake up, as if it was `later` seconds from now.
    pub fn wake(&self, later: f64) {
        waking::look(&self.app, now() + later).unwrap();
    }

    /// The works of the factory, the oldest first.
    pub fn works(&self) -> Vec<Conversation> {
        let mut works = self.app.store.works();
        works.sort_by(|a, b| a.created.total_cmp(&b.created));
        works
    }

    /// Starts a conversation, on the project or on nothing.
    pub fn conversation(&self, source: &str) -> String {
        let made = self.post("/api/conversations", &json!({ "source": source }));
        assert_eq!(made.status, 201, "{made:?}");
        made.body["id"].as_str().unwrap().into()
    }

    /// Reads an address of the tool.
    pub fn get(&self, path: &str) -> Answer {
        self.request("GET", path, &[], None)
    }

    /// Posts to an address of the tool.
    pub fn post(&self, path: &str, body: &Value) -> Answer {
        self.request(
            "POST",
            path,
            &[("Content-Type", "application/json")],
            Some(body.to_string()),
        )
    }

    /// Does something in a conversation, which must not be refused.
    pub fn act(&self, id: &str, action: &str, body: &Value) -> Value {
        let done = self.post(&format!("/api/conversations/{id}/{action}"), body);
        assert_eq!(done.status, 200, "{action}: {done:?}");
        done.body
    }

    /// Where a file of a conversation is shown to the user, or the status of the refusal.
    pub fn shown_at(&self, id: &str, path: &str) -> Result<PathBuf, u16> {
        explorer::place_of(&self.app, id, path).map_err(|error| error.status)
    }

    /// Hands over a request that was said before, with no turn spent on it.
    pub fn hand_over(&self, id: &str) {
        let said = |c: &mut Conversation| {
            c.say(Role::User, "a request", 1.0);
            Ok(())
        };
        self.app.store.change(id, said).unwrap();
        self.act(id, "handoff", &json!({}));
    }

    /// Reads a conversation.
    pub fn show(&self, id: &str) -> Value {
        self.get(&format!("/api/conversations/{id}")).body
    }

    /// Says something, and waits for the answer.
    pub fn talk(&self, id: &str, text: &str) -> Value {
        self.act(id, "messages", &json!({ "text": text }));
        self.rest(id)
    }

    /// Waits until nothing runs for a conversation.
    pub fn rest(&self, id: &str) -> Value {
        self.until(id, |c| {
            c["busy"] == false
                && !["framing", "queued", "working"].contains(&c["phase"].as_str().unwrap())
        })
    }

    /// Waits until a conversation is as wanted.
    pub fn until(&self, id: &str, wanted: impl Fn(&Value) -> bool) -> Value {
        let started = Instant::now();
        loop {
            let c = self.show(id);
            if wanted(&c) {
                return c;
            }
            assert!(started.elapsed() < PATIENCE, "still waiting: {c:#}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Sends a request with any headers. `Host` can be another address than the one it is sent to.
    pub fn request(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<String>,
    ) -> Answer {
        let url = format!("http://127.0.0.1:{}{path}", self.port);
        let key = self.app.key.text();
        let request = headers.iter().fold(
            ureq::http::Request::builder()
                .method(method)
                .uri(url)
                .header("x-fennec-key", key),
            |request, (name, value)| request.header(*name, *value),
        );
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .into();
        let mut answer = agent
            .run(request.body(body.unwrap_or_default()).unwrap())
            .unwrap();
        let text = answer.body_mut().read_to_string().unwrap();
        Answer {
            status: answer.status().as_u16(),
            headers: format!("{:?}", answer.headers()),
            body: serde_json::from_str(&text).unwrap_or(Value::String(text)),
        }
    }
}

/// A plan, as a model writes it.
pub fn plan(check: &str, tasks: &Value) -> String {
    json!({ "title": "The work", "goal": "a goal", "proof": "a proof", "check": check, "tasks": tasks }).to_string()
}

/// The end of a task, as a model writes it.
pub fn done(summary: &str) -> String {
    json!({ "status": "done", "summary": summary }).to_string()
}

/// Texts of the log.
pub fn log(c: &Value) -> Vec<&str> {
    c["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|message| message["text"].as_str().unwrap())
        .collect()
}
