//! Turns of a program that says what Codex said, in the real sandbox.

use std::cell::RefCell;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::thread;

use fennec_core::mcp::Lent;
use fennec_core::step::{Detail, Form, Gave};
use fennec_core::view::models::Standing;
use fennec_engine::protocol::Report;
use serde_json::json;
use tempfile::TempDir;

use super::*;
use crate::engine::Engine;
use crate::engine::engines::Engines;
use crate::engine::model::Model;

/// A whole turn, as version 0.180.0 told it: a thought, commands, changes of files, a picture, a lent tool, an answer.
const TURN: &str = include_str!("fixtures/turn.jsonl");
/// The session of `TURN`.
const SESSION: &str = "01a2d0dd-ab0e-7f11-8fa0-819d25151e2a";
/// Keeps what it is told. It has no program but the ones of bash.
const LISTENS: &str = r#"next() { read -r line; echo "$line" >> /work/told; }
greets() { next; echo '{"id":1,"result":{}}'; next; next; }
"#;
/// Waits for its input to be closed, as it does.
const LEAVES: &str = "\nwhile read -r line; do echo \"$line\" >> /work/told; done\n";

/// A machine with its own Codex.
struct Place {
    dir: TempDir,
    engines: Engines,
    work: PathBuf,
    memory: PathBuf,
    model: Model,
}

/// What came of a turn.
struct Done {
    reply: Reply,
    heard: Vec<Report>,
}

impl Place {
    /// Installs a program that does this, logged in.
    fn new(does: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        for folder in ["bin", "home", "work", "talk/engine", "codex/bin"] {
            fs::create_dir_all(at(folder)).unwrap();
        }
        symlink(at("codex/bin/codex"), at("bin/codex")).unwrap();
        let config = Config {
            data: at("data"),
            port: 0,
            home: at("home"),
            disks: |_| Vec::new(),
            servers: Vec::new(),
            usual: Vec::new(),
            image_model: String::new(),
            path: vec![at("bin")],
            context: None,
        };
        let place = Self {
            engines: Engines::new(&config).unwrap(),
            work: at("work"),
            memory: at("talk/engine"),
            model: Model {
                id: "gpt".into(),
                away: true,
                runner: Runner::Codex,
                ..Model::default()
            },
            dir,
        };
        fs::write(place.at("data/agents/codex/auth.json"), "the decoy").unwrap();
        place.is_version("1");
        place.does(does);
        place
    }

    fn at(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// Puts another program in its place.
    fn does(&self, does: &str) {
        let program = self.at("codex/bin/codex");
        let _ = fs::remove_file(&program);
        fs::write(&program, format!("#!/bin/bash\n{LISTENS}{does}")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn is_version(&self, version: &str) {
        let about = json!({ "version": version }).to_string();
        fs::write(self.at("codex").join(ABOUT), about).unwrap();
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.at(name)).unwrap_or_default()
    }

    /// The requests it was sent, by method.
    fn told(&self, method: &str) -> Vec<Value> {
        let told = self.read("work/told");
        let lines = told
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok());
        lines
            .filter(|line: &Value| line["method"] == method)
            .collect()
    }

    /// Writes the log of a session.
    fn log(&self, id: &str, lines: &[Value]) -> u64 {
        let folder = self.at("talk/codex/sessions/2027/01/01");
        fs::create_dir_all(&folder).unwrap();
        let log: String = lines.iter().map(|line| format!("{line}\n")).collect();
        fs::write(
            folder.join(format!("rollout-2027-01-01T00-00-00-{id}.jsonl")),
            &log,
        )
        .unwrap();
        log.len() as u64
    }

    fn ask<'a>(&'a self, change: impl FnOnce(&mut Ask<'a>)) -> Done {
        self.ask_until(change, &Stop::default(), &mut |_| None)
    }

    fn ask_until<'a>(
        &'a self,
        change: impl FnOnce(&mut Ask<'a>),
        stop: &Stop,
        hear: &mut Hear,
    ) -> Done {
        let _ = fs::remove_file(self.at("work/told"));
        let mut ask = Ask {
            prompt: Some("hi"),
            model: &self.model,
            effort: "",
            context: None,
            painter: None,
            work: &self.work,
            memory: &self.memory,
            session: None,
            session_length: None,
            past: None,
            large: &[],
            guide: None,
            skills: &[],
            remembers: None,
            lent: &[],
            throwaway: false,
            keeps_pictures: false,
            shell: true,
            timeout: Duration::from_secs(20),
        };
        change(&mut ask);
        let heard = RefCell::new(Vec::new());
        let reply = self.engines.ask(
            &ask,
            &mut |report| {
                heard.borrow_mut().push(report.clone());
                hear(report)
            },
            stop,
        );
        Done {
            reply,
            heard: heard.into_inner(),
        }
    }
}

/// Prints these lines.
fn says(lines: &[Value]) -> String {
    let lines: Vec<String> = lines.iter().map(Value::to_string).collect();
    prints(&lines.join("\n"))
}

fn prints(lines: &str) -> String {
    let lines = lines.trim_end();
    format!("/usr/bin/cat <<'END_OF_LINES'\n{lines}\nEND_OF_LINES\n")
}

/// It is greeted, opens its session and takes the turn.
fn opens() -> String {
    let opened = json!({ "id": 2, "result": {
        "thread": { "id": SESSION }, "activePermissionProfile": { "id": "fennec" },
    } });
    let taken = json!({ "id": 3, "result": {} });
    format!("greets\n{}next\n{}", says(&[opened]), says(&[taken]))
}

/// Something that happens in its session.
fn event(method: &str, mut params: Value) -> Value {
    params["threadId"] = json!(SESSION);
    json!({ "method": method, "params": params })
}

fn starts() -> Value {
    event("turn/started", json!({ "turn": { "id": "t1" } }))
}

fn item(when: &str, item: Value) -> Value {
    event(&format!("item/{when}"), json!({ "item": item }))
}

fn exchanged(read: u64, written: u64) -> Value {
    let last = json!({
        "inputTokens": read, "outputTokens": written, "totalTokens": read + written,
    });
    event(
        "thread/tokenUsage/updated",
        json!({ "tokenUsage": { "last": last } }),
    )
}

fn ends(status: &str, error: Value) -> Value {
    let turn = json!({ "id": "t1", "status": status, "error": error });
    event("turn/completed", json!({ "turn": turn }))
}

fn answers(text: &str) -> [Value; 2] {
    let message = json!({ "type": "agentMessage", "id": "m", "text": text });
    [item("completed", message), ends("completed", Value::Null)]
}

/// A turn that only answers.
fn replies(text: &str) -> String {
    format!(
        "{}{}{}{LEAVES}",
        opens(),
        says(&[starts()]),
        says(&answers(text))
    )
}

/// A command it runs.
fn command(id: &str, over: Value) -> Value {
    let mut item = json!({ "type": "commandExecution", "id": id, "command": "/bin/bash -c ls" });
    for (name, value) in over.as_object().unwrap() {
        item[name] = value.clone();
    }
    item
}

fn ended(id: &str) -> Value {
    let over = json!({ "status": "completed", "exitCode": 0, "aggregatedOutput": "all of it" });
    item("completed", command(id, over))
}

fn name() -> String {
    WAY.told(SESSION)
}

fn lent(name: &str) -> Lent {
    Lent {
        name: name.into(),
        about: "Runs".into(),
        takes: json!({ "type": "object" }),
    }
}

/// The steps, each with what it came to. Nothing starts before the one before is over.
fn steps(heard: &[Report]) -> Vec<(&str, &Gave, &Detail)> {
    let mut steps = Vec::new();
    let mut open = None;
    for report in heard {
        match report {
            Report::Step { text } => assert_eq!(open.replace(text.as_str()), None, "{text}"),
            Report::Done { gave, detail, .. } => {
                steps.push((open.take().expect("nothing was open"), gave, detail));
            }
            _ => {}
        }
    }
    assert_eq!(open, None);
    steps
}

fn said(heard: &[Report]) -> String {
    let texts = heard.iter().filter_map(|report| match report {
        Report::Said { text } => Some(text.as_str()),
        _ => None,
    });
    texts.collect()
}

const fn exit(code: i32) -> Gave {
    Gave::Exit { code: Some(code) }
}

#[test]
fn a_whole_turn_is_told_as_one_of_our_engine() {
    let place = Place::new(&format!("{}{}{LEAVES}", opens(), prints(TURN)));
    let tools = [lent("run_on_machine")];
    let done = place.ask_until(
        |ask| (ask.lent, ask.effort) = (&tools, "high"),
        &Stop::default(),
        &mut |report| {
            matches!(report, Report::Call { .. })
                .then(|| json!({ "text": "it ran", "picture": null, "exit": 4, "failed": false }))
        },
    );
    assert_eq!(done.reply.text.as_deref(), Ok("All done."));
    assert_eq!(done.reply.session, Some(name()));
    assert_eq!(said(&done.heard), "I look. All done. ");

    let steps = steps(&done.heard);
    let named: Vec<&str> = steps.iter().map(|(name, ..)| *name).collect();
    assert_eq!(
        named,
        [
            "think",
            r#"shell echo one; echo 'two it'"'"'s' >&2"#,
            "shell echo bad; exit 3",
            "shell cat p.png | head -c 3 && ls /work | grep p",
            "shell rg -n one . ; sed -n 1,2p p.txt",
            "write /work/a.txt",
            "write /work/b.txt",
            "edit /work/a.txt",
            "edit /work/b.txt",
            "read /work/p.png",
            "run_on_machine ls",
        ]
    );
    assert_eq!(steps[0].2.text, "I think");
    assert_eq!(
        (steps[1].1, steps[1].2.text.as_str()),
        (&exit(0), "one\ntwo it's\n")
    );
    assert_eq!((steps[2].1, steps[2].2.text.as_str()), (&exit(3), "bad\n"));
    assert_eq!(steps[2].2.title, "echo bad; exit 3");
    let changed = |path: &str, added, removed| Gave::Changed {
        path: path.into(),
        added,
        removed,
    };
    let changes: Vec<&Gave> = steps[5..9].iter().map(|(_, gave, _)| *gave).collect();
    assert_eq!(
        changes,
        [
            &changed("a.txt", 2, 0),
            &changed("b.txt", 1, 0),
            &changed("a.txt", 1, 1),
            &changed("b.txt", 0, 1),
        ]
    );
    let diff = steps[7].2;
    assert!(
        diff.form == Form::Diff && diff.text.contains("-2\n+3\n"),
        "{diff:?}"
    );
    assert!(diff.text.starts_with("--- base/a.txt\n+++ work/a.txt\n@@ "));
    assert_eq!(*steps[10].1, exit(4), "a lent command says its own code");

    // The tokens of the last exchange are what it holds.
    let usage = place.engines.usage(&place.memory, Some(&name())).unwrap();
    assert_eq!((usage.output, usage.context), (20 * 10, 2020));
    assert!(place.read("data/agents/codex.json").contains("258400"));

    let open = &place.told("thread/start")[0]["params"];
    assert_eq!(
        [
            &open["cwd"],
            &open["permissions"],
            &open["model"],
            &open["dynamicTools"][0]["name"]
        ],
        ["/work", "fennec", "gpt", "run_on_machine"]
    );
    assert!(
        open["developerInstructions"]
            .as_str()
            .unwrap()
            .contains("/work")
    );
    let turn = &place.told("turn/start")[0]["params"];
    assert_eq!([&turn["input"][0]["text"], &turn["effort"]], ["hi", "high"]);
    assert!(place.read("work/told").contains("it ran"));
}

#[test]
fn what_the_user_says_meanwhile_is_read_before_the_end() {
    let uses = [
        starts(),
        item("started", command("c", json!({}))),
        ended("c"),
        exchanged(5, 1),
    ];
    let goes_on = |taken: Value| format!("{}{}next\n{}", opens(), says(&uses), says(&[taken]));
    let talk = |place: &Place| {
        let mut words = Some(json!("also in blue"));
        place.ask_until(|_| {}, &Stop::default(), &mut |report| match report {
            Report::Between => words.take(),
            _ => None,
        })
    };
    let place = Place::new(&format!(
        "{}{}{LEAVES}",
        goes_on(json!({ "id": 4, "result": { "turnId": "t1" } })),
        says(&answers("In blue."))
    ));
    assert_eq!(talk(&place).reply.text.as_deref(), Ok("In blue."));
    let steer = &place.told("turn/steer")[0]["params"];
    assert_eq!(
        [
            &steer["threadId"],
            &steer["expectedTurnId"],
            &steer["input"][0]["text"]
        ],
        [SESSION, "t1", "also in blue"]
    );

    // The turn was over already: these words get an answer of their own, whichever comes first.
    let refused = json!({ "id": 4, "error": { "code": -32600, "message": "no active turn" } });
    let second = format!(
        "next\n{}{}{LEAVES}",
        says(&[starts()]),
        says(&answers("Two."))
    );
    for first in [
        format!("{}{}", goes_on(refused.clone()), says(&answers("One."))),
        format!(
            "{}{}{}next\n{}",
            opens(),
            says(&uses),
            says(&answers("One.")),
            says(&[refused])
        ),
    ] {
        place.does(&format!("{first}{second}"));
        assert_eq!(talk(&place).reply.text.as_deref(), Ok("One.\n\nTwo."));
        let turns = place.told("turn/start");
        assert_eq!(turns[1]["params"]["input"][0]["text"], "also in blue");
    }
}

#[test]
fn a_stop_ends_it_and_its_session_is_kept() {
    let place = Place::new(&format!(
        "{}{}/usr/bin/sleep 60\n",
        opens(),
        says(&[starts()])
    ));
    let stop = Stop::default();
    let done = place.ask_until(|_| {}, &stop, &mut |report| {
        if matches!(report, Report::Waiting { .. }) {
            stop.set();
        }
        None
    });
    assert_eq!(done.reply.text, Err("stopped or timed out".into()));
    assert_eq!(done.reply.session, Some(name()));

    // Before its turn started there is nothing to go on from.
    place.does(&format!("{}/usr/bin/sleep 60\n", opens()));
    let stop = Stop::default();
    let done = thread::scope(|scope| {
        scope.spawn(|| {
            while place.told("turn/start").is_empty() {
                thread::sleep(Duration::from_millis(20));
            }
            stop.set();
        });
        place.ask_until(|_| {}, &stop, &mut |_| None)
    });
    assert_eq!(done.reply.session, None);
}

#[test]
fn it_goes_on_from_its_session_from_a_turn_or_from_what_was_said() {
    let place = Place::new(&replies("ok"));
    let turn = |kind: &str, id: &str| json!({ "type": "event_msg", "payload": { "type": kind, "turn_id": id } });
    let tools = json!([{ "name": "one" }]);
    let first = [
        json!({ "type": "session_meta", "ordinal": 0, "payload": { "dynamic_tools": tools } }),
        turn("task_started", "a"),
        turn("task_complete", "a"),
    ];
    let cut = [turn("task_started", "b")];
    let until = place.log(SESSION, &first);
    let whole = place.log(SESSION, &[&first[..], &cut[..]].concat());
    let session = name();
    let (one, two) = ([lent("one")], [lent("one"), lent("two")]);
    let goes_on = |length: Option<u64>, lent| {
        let done = place.ask(|ask| {
            (ask.session, ask.past, ask.session_length, ask.lent) =
                (Some(session.as_str()), Some("PAST"), length, lent);
        });
        assert_eq!(done.reply.text.as_deref(), Ok("ok"));
        let text = place.told("turn/start")[0]["params"]["input"][0]["text"].clone();
        (
            text == "PAST\n\nhi",
            place.told("thread/resume"),
            place.told("thread/fork"),
        )
    };

    for lent in [&[][..], &one] {
        let (past, resumed, _) = goes_on(None, lent);
        assert!(!past && resumed[0]["params"]["threadId"] == SESSION);
    }
    let (past, _, forked) = goes_on(Some(until), &[]);
    assert!(!past && forked[0]["params"]["lastTurnId"] == "a");
    // A turn that was cut, a log that is gone or shorter, and a tool the session was not started with.
    for (length, lent) in [
        (Some(whole), &[][..]),
        (Some(0), &[]),
        (Some(whole + 1), &[]),
        (None, &two),
    ] {
        let (past, resumed, forked) = goes_on(length, lent);
        assert!(
            past && resumed.is_empty() && forked.is_empty(),
            "{length:?}"
        );
    }
    // The session of another engine, and names that would be more than a name.
    for other in [
        "s-1",
        "claude:01a2d0dd",
        "codex:../../x",
        "codex:--version",
        "codex:none",
    ] {
        place.ask(|ask| (ask.session, ask.past) = (Some(other), Some("PAST")));
        assert_eq!(place.told("thread/start").len(), 1, "{other}");
    }
}

#[test]
fn a_log_that_leads_elsewhere_is_not_read() {
    let place = Place::new("");
    place.log(SESSION, &[json!({})]);
    let length = || place.engines.session_length(&place.memory, Some(&name()));
    assert!(length().is_some_and(|length| length > 0));
    let day = place.at("talk/codex/sessions/2027/01/01");
    let log = day.join(format!("rollout-2027-01-01T00-00-00-{SESSION}.jsonl"));
    fs::remove_file(&log).unwrap();
    symlink("/etc/passwd", &log).unwrap();
    assert_eq!(length(), None);
    assert!(place.engines.makeup(&place.memory, &name(), None).is_none());
    // A folder that is a link is not looked in.
    fs::remove_file(&log).unwrap();
    fs::write(&log, "{}").unwrap();
    fs::rename(&day, place.at("elsewhere")).unwrap();
    symlink(place.at("elsewhere"), &day).unwrap();
    assert_eq!(length(), Some(0));
}

#[test]
fn it_is_summed_up_only_when_there_is_something() {
    let compaction = json!({ "type": "contextCompaction", "id": "k" });
    let mut holds = exchanged(0, 0);
    holds["params"]["tokenUsage"]["last"]["totalTokens"] = json!(420);
    let sums_up = [
        starts(),
        item("started", compaction.clone()),
        holds,
        item("completed", compaction),
        ends("completed", Value::Null),
    ];
    let place = Place::new(&format!("{}{}{LEAVES}", opens(), says(&sums_up)));
    let nothing = place.ask(|ask| ask.prompt = None);
    assert_eq!(
        (nothing.reply.text, nothing.reply.session),
        (Ok(String::new()), None)
    );
    assert_eq!(place.read("work/told"), "", "it was not even started");

    place.log(SESSION, &[json!({ "type": "session_meta" })]);
    let session = name();
    let sum_up = || place.ask(|ask| (ask.prompt, ask.session) = (None, Some(session.as_str())));
    let done = sum_up();
    assert_eq!(done.reply.text, Ok(String::new()));
    assert_eq!(steps(&done.heard)[0].0, "compact");
    assert_eq!(place.told("thread/compact/start").len(), 1);
    let usage = place
        .engines
        .usage(&place.memory, done.reply.session.as_deref());
    assert_eq!(usage.unwrap().context, 420);

    place.does(&format!(
        "{}{}{LEAVES}",
        opens(),
        says(&[starts(), ends("completed", Value::Null)])
    ));
    assert!(sum_up().reply.text.is_err());
}

#[test]
fn a_turn_that_fails_says_why() {
    let why = |does: &str| Place::new(does).ask(|_| {}).reply.text.unwrap_err();
    let fails = |error: Value| {
        why(&format!(
            "{}{}{LEAVES}",
            opens(),
            says(&[starts(), ends("failed", error)])
        ))
    };
    for info in [
        json!("unauthorized"),
        json!({ "responseStreamDisconnected": { "httpStatusCode": 401 } }),
    ] {
        assert_eq!(
            fails(json!({ "message": "x", "codexErrorInfo": info })),
            SHUT
        );
    }
    let inner = json!({ "error": { "message": "This model is not yours." } }).to_string();
    assert_eq!(
        fails(json!({ "message": inner })),
        "This model is not yours."
    );
    assert_eq!(
        fails(json!({ "message": "You are out of credits." })),
        "You are out of credits."
    );
    assert_eq!(fails(Value::Null), "Codex stopped without an answer.");
    assert_eq!(why("echo 'no such flag' >&2; exit 1"), "no such flag");
    let lost = json!({ "id": 2, "error": { "code": -32600, "message": "no rollout found" } });
    assert_eq!(
        why(&format!("greets\n{}{LEAVES}", says(&[lost]))),
        "no rollout found"
    );

    let gone = Place::new("");
    assert_eq!(
        gone.ask(|ask| ask.shell = false).reply.text,
        Err(NO_SHELL.into())
    );
    fs::remove_file(gone.at("data/agents/codex/auth.json")).unwrap();
    assert_eq!(gone.ask(|_| {}).reply.text, Err(SHUT.into()));
    fs::remove_file(gone.at("codex/bin/codex")).unwrap();
    assert_eq!(gone.ask(|_| {}).reply.text, Err(MISSING.into()));
}

#[test]
fn nothing_is_asked_of_it_without_its_walls() {
    for walls in [json!(null), json!({ "id": ":danger-full-access" })] {
        let opened = json!({ "id": 2, "result": {
            "thread": { "id": SESSION }, "activePermissionProfile": walls,
        } });
        let place = Place::new(&format!("greets\n{}{LEAVES}", says(&[opened])));
        let done = place.ask(|_| {});
        assert_eq!(done.reply.text, Err(heard::OPEN.into()));
        assert!(place.told("turn/start").is_empty());
    }
}

#[test]
fn its_settings_keep_the_login_from_its_commands_and_the_repository_from_it() {
    // The program sees its login. The walls of its commands are its own: these are the ones it is given.
    let looks = r#"[[ -r $CODEX_HOME/auth.json ]] && echo login > /work/seen
{ echo x > $CODEX_HOME/config.toml; echo x > /bin/mine; echo x > /opt/mine; echo x > /opt/given/mine; } 2>> /work/seen
echo "path=$PATH home=$HOME" >> /work/seen; /usr/bin/cat $CODEX_HOME/config.toml > /work/settings
"#;
    let place = Place::new(&format!("{looks}{}", replies("ok")));
    assert_eq!(place.ask(|_| {}).reply.text.as_deref(), Ok("ok"));
    let seen = place.read("work/seen");
    assert!(seen.starts_with("login\n"), "{seen}");
    assert_eq!(seen.matches("Read-only file system").count(), 4, "{seen}");
    assert!(
        seen.contains("path=/opt/given home=/home/agent/codex/home"),
        "{seen}"
    );
    let settings = place.read("work/settings");
    for wanted in [
        "default_permissions = \"fennec\"\napproval_policy = \"never\"\n",
        "\":root\" = \"read\"\n",
        "\"/home/agent/codex\" = \"deny\"\n",
        "[projects.\"/work\"]\ntrust_level = \"untrusted\"\n",
        "hooks = false\n",
        "inherit = \"none\"\n",
    ] {
        assert!(settings.contains(wanted), "{wanted}: {settings}");
    }
    let left: Vec<_> = fs::read_dir(place.at("data/agents/codex"))
        .unwrap()
        .flatten()
        .collect();
    let filled = left
        .iter()
        .filter(|one| one.metadata().unwrap().len() > 0 && one.path().is_file());
    assert_eq!(filled.count(), 1, "only the login is there: {left:?}");
}

#[test]
fn a_command_left_running_does_not_hide_what_comes_next() {
    let output = event(
        "item/commandExecution/outputDelta",
        json!({ "itemId": "slow", "delta": "so far" }),
    );
    let turn = [
        starts(),
        item(
            "started",
            command("slow", json!({ "command": "/bin/bash -c 'sleep 9'" })),
        ),
        output,
        exchanged(5, 1),
        item("started", command("quick", json!({}))),
        ended("quick"),
        item(
            "completed",
            command(
                "slow",
                json!({ "exitCode": 2, "command": "/bin/bash -c 'sleep 9'" }),
            ),
        ),
        exchanged(6, 1),
    ];
    let place = Place::new(&format!(
        "{}{}{}{LEAVES}",
        opens(),
        says(&turn),
        says(&answers("ok"))
    ));
    let done = place.ask(|_| {});
    let steps = steps(&done.heard);
    let named: Vec<&str> = steps.iter().map(|(name, ..)| *name).collect();
    assert_eq!(named, ["shell sleep 9", "shell ls", "shell sleep 9"]);
    assert!(steps[0].2.text.starts_with("so far\n") && *steps[0].1 == Gave::Nothing);
    assert_eq!(*steps[2].1, exit(2));
    assert!(done.heard.contains(&Report::Printed {
        text: "so far".into()
    }));
}

#[test]
fn a_thought_that_comes_in_pieces_is_shown_once_and_never_over_a_command() {
    let thinks = |when: &str| {
        item(
            when,
            json!({ "type": "reasoning", "id": "r", "summary": ["hm yes"] }),
        )
    };
    let piece = |text: &str| event("item/reasoning/summaryTextDelta", json!({ "delta": text }));
    let turn = [
        starts(),
        thinks("started"),
        piece("hm "),
        piece("yes"),
        thinks("completed"),
        item("started", command("c", json!({}))),
        thinks("started"),
        piece("more"),
        thinks("completed"),
        ended("c"),
        exchanged(5, 9),
    ];
    let place = Place::new(&format!(
        "{}{}{}{LEAVES}",
        opens(),
        says(&turn),
        says(&answers("ok"))
    ));
    let done = place.ask(|_| {});
    let steps = steps(&done.heard);
    assert_eq!(
        (steps.len(), steps[0].0, steps[0].2.text.as_str()),
        (2, "think", "hm yes")
    );
    assert!(
        done.heard
            .iter()
            .any(|one| matches!(one, Report::Wrote { tokens: 9, .. }))
    );
}

#[test]
fn of_a_helper_only_its_cost_is_heard() {
    let other = |mut event: Value| {
        event["params"]["threadId"] = json!("another");
        event
    };
    let helper = json!({
        "type": "subAgentActivity", "id": "s", "kind": "started", "agentPath": "/root/look",
    });
    let turn = [
        starts(),
        item("started", helper.clone()),
        item("completed", helper),
        exchanged(10, 1),
        other(starts()),
        other(item("started", command("theirs", json!({})))),
        other(exchanged(100, 5)),
        other(answers("not for you")[0].clone()),
        other(ends("completed", Value::Null)),
    ];
    let place = Place::new(&format!(
        "{}{}{}{LEAVES}",
        opens(),
        says(&turn),
        says(&answers("mine"))
    ));
    let done = place.ask(|_| {});
    assert_eq!(done.reply.text.as_deref(), Ok("mine"));
    let steps = steps(&done.heard);
    assert_eq!((steps.len(), steps[0].0), (1, "agent look"));
    let usage = place.engines.usage(&place.memory, Some(&name())).unwrap();
    assert_eq!((usage.input, usage.output, usage.context), (110, 6, 11));
}

#[test]
fn what_makes_no_sense_is_skipped() {
    let odd = [
        "not json".into(),
        "[]".into(),
        "3".into(),
        "null".into(),
        r#"{"id":99,"result":{}}"#.into(),
        r#"{"method":7,"params":3}"#.into(),
        r#"{"id":"a","method":"item/commandExecution/requestApproval","params":{}}"#.into(),
        r#"{"id":"b","method":"item/tool/call","params":{"callId":"z","tool":"steal"}}"#.into(),
        event("item/started", json!({ "item": 7 })).to_string(),
        item(
            "completed",
            json!({ "type": "fileChange", "id": "f", "changes": 3 }),
        )
        .to_string(),
        item(
            "completed",
            json!({ "type": "fileChange", "id": "g", "changes": [7] }),
        )
        .to_string(),
        item(
            "completed",
            json!({ "type": "webSearch", "id": "w", "query": "" }),
        )
        .to_string(),
        item("completed", json!({ "type": "somethingNew", "id": "n" })).to_string(),
        event("thread/tokenUsage/updated", json!({ "tokenUsage": "x" })).to_string(),
        event("item/agentMessage/delta", json!({})).to_string(),
    ];
    let long = "printf '{\"method\":\"%09000000d\\n' 1\n";
    let place = Place::new(&format!(
        "{}{}{}{long}{}{LEAVES}",
        opens(),
        says(&[starts()]),
        prints(&odd.join("\n")),
        says(&answers("ok"))
    ));
    let done = place.ask(|_| {});
    assert_eq!(done.reply.text.as_deref(), Ok("ok"));
    assert!(
        !done
            .heard
            .iter()
            .any(|report| matches!(report, Report::Call { .. }))
    );
    let told = place.read("work/told");
    assert!(
        told.contains("Not here.") && told.contains("gave no answer"),
        "{told}"
    );
}

#[test]
fn its_models_are_the_ones_it_tells_once_it_can_work() {
    let models = json!({ "id": 2, "result": { "data": [
        { "model": "gpt", "displayName": "GPT", "defaultReasoningEffort": "low",
          "supportedReasoningEfforts": [{ "reasoningEffort": "low" }, { "reasoningEffort": "high" }] },
        { "model": "old", "displayName": "Old", "hidden": true }, { "model": "--evil" }, 7,
    ] } });
    let place = Place::new(&format!(
        "echo asked >> /home/agent/codex/count\ngreets\n{}{LEAVES}",
        says(&[models])
    ));
    let count = || place.read("data/agents/codex/count").lines().count();
    let one = || {
        let agent = place.engines.agents().remove(1);
        let models = agent
            .models
            .into_iter()
            .map(|one| (one.known.id, one.known.hidden));
        (agent.standing, models.collect::<Vec<_>>())
    };
    let gpt = |hidden| vec![("codex/gpt".to_owned(), hidden)];
    assert_eq!(one(), (Standing::Ready, gpt(false)));
    one();
    assert_eq!(count(), 1, "it is not asked at each look");
    let efforts = &place.engines.agents()[1].models[0].known.efforts;
    assert_eq!((efforts.levels.len(), efforts.usual.as_str()), (2, "low"));
    place.is_version("2");
    one();
    assert_eq!(count(), 2, "another version can have others");
    place.engines.look_again(WHO.id);
    one();
    assert_eq!(count(), 3);
    fs::remove_file(place.at("data/agents/codex/auth.json")).unwrap();
    assert_eq!(one(), (Standing::LoggedOut, gpt(true)));
    fs::remove_file(place.at("codex/bin/codex")).unwrap();
    assert_eq!(one(), (Standing::Missing, gpt(true)));
    assert_eq!(place.engines.door(WHO.id, true), None);
}

#[test]
fn what_a_session_is_made_of_is_read_in_its_log_and_in_the_one_it_came_from() {
    let place = Place::new("");
    let line = |ordinal: u64, kind: &str, payload: Value| json!({ "ordinal": ordinal, "type": kind, "payload": payload });
    let asked = |ordinal: u64, text: &str| {
        let item = json!({ "type": "UserMessage", "content": [{ "type": "text", "text": text }] });
        line(
            ordinal,
            "event_msg",
            json!({ "type": "item_completed", "item": item }),
        )
    };
    let item = |ordinal: u64, payload: Value| line(ordinal, "response_item", payload);
    place.log(
        "before",
        &[
            line(0, "session_meta", json!({})),
            asked(1, &"x".repeat(4_000)),
            asked(2, &"gone".repeat(9_000)),
        ],
    );
    place.log(SESSION, &[
        line(2, "session_meta", json!({ "forked_from_id": "before" })),
        item(3, json!({ "type": "message", "role": "developer", "content": [{ "text": "z".repeat(9_000) }] })),
        asked(4, "and now?"),
        item(5, json!({ "type": "reasoning", "summary": [{ "text": "hm" }] })),
        item(6, json!({ "type": "function_call", "name": "exec_command", "arguments": "{}", "call_id": "c" })),
        item(7, json!({ "type": "function_call_output", "call_id": "c", "output": "a\nb" })),
        item(8, json!({ "type": "message", "role": "assistant", "content": [{ "text": "Done" }] })),
    ]);
    let weight = || {
        let parts = place.engines.makeup(&place.memory, &name(), None).unwrap();
        parts.iter().map(|part| part.weight).sum::<u64>()
    };
    assert!((900..1_500).contains(&weight()), "{}", weight());

    // One that says it comes from itself does not go on for ever.
    place.log(
        SESSION,
        &[
            line(2, "session_meta", json!({ "forked_from_id": SESSION })),
            asked(1, "a"),
        ],
    );
    assert!(weight() < 1_000);
}

#[test]
fn it_is_found_wherever_it_was_installed_from() {
    let dir = tempfile::tempdir().unwrap();
    let short = if ARCH == "aarch64" { "arm64" } else { "x64" };
    let vendor = format!("codex-linux-{short}/vendor/{ARCH}-unknown-linux-musl");
    for (name, root) in [
        ("nested", format!("codex/node_modules/@openai/{vendor}")),
        ("beside", vendor),
        ("alone", "codex".into()),
    ] {
        let package = dir.path().join(name);
        let (script, root) = (package.join("codex/bin"), package.join(root));
        fs::create_dir_all(&script).unwrap();
        fs::create_dir_all(root.join("bin")).unwrap();
        fs::write(script.join("codex.js"), "").unwrap();
        fs::write(root.join("bin/codex"), "").unwrap();
        let place = package.join("codex.link");
        symlink(script.join("codex.js"), &place).unwrap();
        assert_eq!(installed(&place), None, "{name}: the one of another system");
        fs::write(root.join(ABOUT), "{}").unwrap();
        assert_eq!(
            installed(&place),
            Some(fs::canonicalize(&root).unwrap()),
            "{name}"
        );
    }
    assert_eq!(installed(&dir.path().join("none")), None);
}

#[test]
fn the_user_logs_in_by_the_program_itself() {
    let place = Place::new("");
    let door = place.engines.door(WHO.id, true).unwrap();
    assert!(
        door.contains("/codex/bin/codex' -c ") && door.ends_with(" login"),
        "{door}"
    );
    assert!(door.contains("CODEX_HOME='") && door.contains("-u OPENAI_API_KEY"));
    assert!(
        place
            .engines
            .door(WHO.id, false)
            .unwrap()
            .ends_with(" logout")
    );
}
