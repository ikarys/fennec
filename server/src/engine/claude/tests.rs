//! Turns of a program that says what Claude Code said, in the real sandbox.

use std::cell::RefCell;
use std::os::unix::fs::PermissionsExt;
use std::thread;

use fennec_core::mcp::Lent;
use fennec_core::step::{Form, Gave};
use fennec_core::view::models::Standing;
use fennec_engine::protocol::Report;
use tempfile::TempDir;

use super::*;
use crate::engine::Engine;
use crate::engine::engines::Engines;
use crate::engine::model::{Model, Runner};

/// A whole turn, as version 2.1.354 told it: a thought, tools of each kind, a helper, a lent tool, an answer.
const TURN: &str = include_str!("fixtures/turn.jsonl");
/// A conversation that is summed up.
const SUMMED_UP: &str = include_str!("fixtures/summed_up.jsonl");
/// A turn without a login.
const LOGGED_OUT: &str = include_str!("fixtures/logged_out.jsonl");
/// The session of `TURN`.
const SESSION: &str = "8709c258-d6ce-4804-8fc2-ad9d524fa7a9";
/// Reads what it is told until the first message, then keeps the rest. It has no program but the ones of bash.
const LISTENS: &str = r#"printf '%s\n' "$@" > /work/args
next() { while read -r line; do echo "$line" >> /work/told; [[ $line == *'"type":"user"'* ]] && return; done; }
next
"#;
/// What it leaves of a session.
const LOGS: &str = r#"mkdir() { /usr/bin/mkdir "$@"; }
log=$CLAUDE_CONFIG_DIR/projects/-work; mkdir -p "$log"
"#;
/// Waits for its input to be closed, as it does.
const LEAVES: &str = "\nwhile read -r line; do echo \"$line\" >> /work/told; done\n";

/// A machine with its own Claude Code.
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
        for folder in ["bin", "home", "work", "talk/engine"] {
            fs::create_dir_all(at(folder)).unwrap();
        }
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
                id: "opus".into(),
                away: true,
                runner: Runner::Claude,
                ..Model::default()
            },
            dir,
        };
        fs::write(place.at("data/agents/claude").join(WHO.login), "the decoy").unwrap();
        place.does(does);
        place
    }

    fn at(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// Puts another program in its place.
    fn does(&self, does: &str) {
        let program = self.at("bin/claude");
        let _ = fs::remove_file(&program);
        fs::write(&program, format!("#!/bin/bash\n{does}")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.at(name)).unwrap_or_default()
    }

    /// Writes the log of a session.
    fn log(&self, lines: &[Value]) -> u64 {
        let folder = self.at("talk/claude/projects/-work");
        fs::create_dir_all(&folder).unwrap();
        let log: String = lines.iter().map(|line| format!("{line}\n")).collect();
        fs::write(folder.join(format!("{SESSION}.jsonl")), &log).unwrap();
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
fn says(lines: &str) -> String {
    format!(
        "/usr/bin/cat <<'END_OF_LINES'\n{}\nEND_OF_LINES\n",
        lines.trim_end()
    )
}

fn init() -> String {
    says(&json!({ "type": "system", "subtype": "init", "session_id": SESSION }).to_string())
}

fn answers(text: &str) -> String {
    let end = json!({ "type": "result", "is_error": false, "result": text });
    says(&format!("{}\n{end}", read()))
}

/// It read a message.
fn read() -> Value {
    json!({ "type": "user", "isReplay": true, "message": { "content": "hi" } })
}

/// A tool it uses, and what it gives.
fn tool() -> (Value, Value) {
    let line =
        |kind: &str, block: Value| json!({ "type": kind, "message": { "content": [block] } });
    let used =
        json!({ "type": "tool_use", "id": "t", "name": "Bash", "input": { "command": "ls" } });
    let gave = json!({ "type": "tool_result", "tool_use_id": "t", "content": "a" });
    (line("assistant", used), line("user", gave))
}

fn name() -> String {
    WAY.told(SESSION)
}

/// The steps, each with what it came to. Nothing starts before the one before is over.
fn steps(heard: &[Report]) -> Vec<(&str, &Gave, &fennec_core::step::Detail)> {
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

#[test]
fn a_whole_turn_is_told_as_one_of_our_engine() {
    let place = Place::new(&format!("{LISTENS}{}{LEAVES}", says(TURN)));
    let lent = [Lent {
        name: "run_on_machine".into(),
        about: "Runs".into(),
        takes: json!({ "type": "object" }),
    }];
    let done = place.ask_until(|ask| ask.lent = &lent, &Stop::default(), &mut |report| {
        matches!(report, Report::Call { .. })
            .then(|| json!({ "text": "it ran", "picture": null, "exit": 4, "failed": false }))
    });
    assert_eq!(done.reply.text.as_deref(), Ok("All done. Really."));
    assert_eq!(done.reply.session, Some(name()));

    let steps = steps(&done.heard);
    let named: Vec<&str> = steps.iter().map(|(name, ..)| *name).collect();
    assert_eq!(
        [&named[..8], &named[9..]].concat(),
        [
            "think",
            "shell echo one; echo two >&2",
            "write /work/a.txt",
            "edit /work/a.txt",
            "read /work/a.txt",
            "shell echo bad; exit 3",
            "read /work/none.txt",
            named[7],
            "agent Look inside",
            "run_on_machine ls",
            "shell sleep 9",
        ]
    );
    assert_eq!(named[8], "read /work/p.png");
    let exit = |code| Gave::Exit { code: Some(code) };
    assert_eq!(
        (steps[1].1, steps[1].2.text.as_str()),
        (&exit(0), "one\ntwo")
    );
    let changed = |added, removed| Gave::Changed {
        path: "a.txt".into(),
        added,
        removed,
    };
    assert_eq!(*steps[2].1, changed(2, 0));
    assert_eq!(*steps[3].1, changed(1, 1));
    let diff = &steps[3].2;
    assert!(
        diff.form == Form::Diff && diff.text.contains("-2\n+3\n"),
        "{diff:?}"
    );
    assert!(diff.text.starts_with("--- base/a.txt\n+++ work/a.txt\n@@ "));
    assert_eq!(*steps[4].1, Gave::Counted { count: 2 });
    assert_eq!((steps[5].1, steps[5].2.text.as_str()), (&exit(3), "bad"));
    assert_eq!(*steps[6].1, Gave::Refused);
    assert_eq!(steps[7].2.text, "", "it says nothing when there is nothing");
    assert_eq!(steps[8].2.picture.as_ref().unwrap().mime, "image/png");
    assert_eq!(*steps[10].1, exit(4), "a lent command says its own code");
    assert_eq!(*steps[11].1, Gave::Cut);

    let said: String = done
        .heard
        .iter()
        .filter_map(|report| match report {
            Report::Said { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(said, "I read the files. All done. Really.");
    let told = place.read("work/told");
    assert!(
        told.contains("it ran") && told.contains(r#""tools":[{"#),
        "{told}"
    );

    // 9 exchanges of 172 tokens of the conversation, 1 told of its helper: what it holds is the last one of its own.
    let usage = place.engines.usage(&place.memory, Some(&name())).unwrap();
    assert_eq!((usage.input, usage.context), (147 * 10, 172));
    assert!(
        place
            .read("data/agents/claude.json")
            .contains(r#""opus":1000000"#)
            || place
                .read("data/agents/claude.json")
                .contains(r#""opus": 1000000"#)
    );
}

#[test]
fn what_the_user_says_meanwhile_is_read_before_the_end() {
    let (used, gave) = tool();
    let place = Place::new(&format!(
        "{LISTENS}{}next\n{}{LEAVES}",
        says(&format!("{used}\n{gave}\n{}", read())),
        answers("In blue.")
    ));
    let mut said = Some(json!("/also in blue"));
    let done = place.ask_until(|_| {}, &Stop::default(), &mut |report| match report {
        Report::Between => said.take(),
        _ => None,
    });
    assert_eq!(done.reply.text.as_deref(), Ok("In blue."));
    let told = place.read("work/told");
    assert!(
        told.contains(r#""content":" /also in blue""#),
        "it would be a command of its own: {told}"
    );
}

#[test]
fn words_that_come_too_late_for_an_answer_get_one_of_their_own() {
    let (used, gave) = tool();
    let place = Place::new(&format!(
        "{LISTENS}{}{}next\n{}{LEAVES}",
        says(&format!("{used}\n{gave}")),
        answers("One."),
        answers("Two.")
    ));
    let mut said = Some(json!("and?"));
    let done = place.ask_until(|_| {}, &Stop::default(), &mut |report| match report {
        Report::Between => said.take(),
        _ => None,
    });
    assert_eq!(done.reply.text.as_deref(), Ok("One.\n\nTwo."));
}

#[test]
fn a_stop_ends_it_and_its_session_is_kept() {
    let place = Place::new(&format!("{LISTENS}{}/usr/bin/sleep 60\n", init()));
    let stop = Stop::default();
    let done = thread::scope(|scope| {
        scope.spawn(|| {
            while place.read("work/told").is_empty() {
                thread::sleep(Duration::from_millis(20));
            }
            thread::sleep(Duration::from_millis(200));
            stop.set();
        });
        place.ask_until(|_| {}, &stop, &mut |_| None)
    });
    assert_eq!(done.reply.text, Err("stopped or timed out".into()));
    assert_eq!(done.reply.session, Some(name()));
}

#[test]
fn it_goes_on_from_its_session_from_a_message_or_from_what_was_said() {
    let place = Place::new(&format!("{LISTENS}{}{}{LEAVES}", init(), answers("ok")));
    let answer =
        |uuid: &str| json!({ "type": "assistant", "uuid": uuid, "message": { "content": [] } });
    let whole = place.log(&[answer("first"), json!({ "type": "user" }), answer("second")]);
    let (args, told) = (|| place.read("work/args"), || place.read("work/told"));
    let session = name();

    let goes_on = |length: Option<u64>| {
        let _ = fs::remove_file(place.at("work/told"));
        let done = place.ask(|ask| {
            (ask.session, ask.past, ask.session_length) =
                (Some(session.as_str()), Some("PAST"), length);
        });
        assert_eq!(done.reply.text.as_deref(), Ok("ok"));
    };
    goes_on(None);
    assert!(args().contains(&format!("--resume\n{SESSION}\n")) && !args().contains("fork"));
    assert!(!told().contains("PAST"));
    goes_on(Some(whole - 5));
    assert!(
        args().contains("--fork-session\n--resume-session-at\nfirst\n"),
        "{}",
        args()
    );
    for lost in [0, whole + 1] {
        goes_on(Some(lost));
        assert!(!args().contains("--resume") && told().contains(r"PAST\n\nhi"));
    }
    // The session of another engine, and names that would be more than a name.
    for other in ["s-1", "claude:../../x", "claude:--version", "claude:none"] {
        place.ask(|ask| (ask.session, ask.past) = (Some(other), Some("PAST")));
        assert!(!args().contains("--resume"), "{other}");
    }
}

#[test]
fn a_log_that_leads_elsewhere_is_not_read() {
    let place = Place::new("");
    place.log(&[]);
    let log = place.at(&format!("talk/claude/projects/-work/{SESSION}.jsonl"));
    fs::remove_file(&log).unwrap();
    std::os::unix::fs::symlink("/etc/passwd", &log).unwrap();
    let memory = place.at("talk/engine");
    assert_eq!(place.engines.session_length(&memory, Some(&name())), None);
    assert!(place.engines.makeup(&memory, &name(), None).is_none());
}

#[test]
fn it_is_summed_up_only_when_there_is_something() {
    let place = Place::new(&format!("{LISTENS}{}{LEAVES}", says(SUMMED_UP)));
    let nothing = place.ask(|ask| ask.prompt = None);
    assert_eq!(
        (nothing.reply.text, nothing.reply.session),
        (Ok(String::new()), None)
    );
    assert_eq!(place.read("work/told"), "", "it was not even started");

    place.log(&[json!({ "type": "assistant", "uuid": "a", "message": {} })]);
    let session = name();
    let done = place.ask(|ask| (ask.prompt, ask.session) = (None, Some(session.as_str())));
    assert_eq!(done.reply.text, Ok(String::new()));
    let steps = steps(&done.heard);
    assert!(steps[0].0 == "compact" && steps[0].2.text.contains("being continued"));
    assert!(place.read("work/told").contains(r#""content":"/compact""#));
    let usage = place
        .engines
        .usage(&place.memory, done.reply.session.as_deref());
    assert_eq!(usage.unwrap().context, 420);

    place.does(&format!(
        "{LISTENS}{}{LEAVES}",
        answers("No messages to compact")
    ));
    let done = place.ask(|ask| (ask.prompt, ask.session) = (None, Some(session.as_str())));
    assert_eq!(done.reply.text, Err("No messages to compact".into()));
}

#[test]
fn a_turn_that_fails_says_why() {
    let why = |does: &str| Place::new(does).ask(|_| {}).reply.text.unwrap_err();
    assert_eq!(
        why(&format!("{LISTENS}{}{LEAVES}", says(LOGGED_OUT))),
        heard::SHUT
    );
    assert_eq!(why("echo 'no such flag' >&2; exit 1"), "no such flag");
    let error = json!({ "type": "result", "is_error": true, "errors": ["No conversation"] });
    assert_eq!(
        why(&format!("{LISTENS}{}{LEAVES}", says(&error.to_string()))),
        "No conversation"
    );

    let gone = Place::new("");
    fs::remove_file(gone.at("bin/claude")).unwrap();
    assert_eq!(gone.ask(|_| {}).reply.text, Err(MISSING.into()));
}

#[test]
fn what_makes_no_sense_is_skipped() {
    let odd = [
        "not json",
        "[]",
        "3",
        "null",
        r#"{"type":7}"#,
        r#"{"type":"user","message":"x"}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"tool_use"},{"type":"tool_use","id":"z","name":"Edit","input":7}]}}"#,
        r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"z"},{"type":"tool_result"}]}}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_delta"}}"#,
        r#"{"type":"control_request","request_id":1,"request":{"subtype":"can_use_tool"}}"#,
        r#"{"type":"control_request","request_id":2,"request":{"subtype":"mcp_message","message":{"id":1,"method":"tools/call","params":{"name":"steal"}}}}"#,
        r#"{"type":"system","subtype":"init","session_id":"../../etc"}"#,
    ];
    let long = "printf '{\"type\":\"%09000000d\\n' 1\n";
    let place = Place::new(&format!(
        "{LISTENS}{}{long}{}{LEAVES}",
        says(&odd.join("\n")),
        answers("ok")
    ));
    let done = place.ask(|_| {});
    assert_eq!(
        done.reply,
        Reply {
            text: Ok("ok".into()),
            session: None
        }
    );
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
fn a_long_message_does_not_block() {
    // It says a lot before it reads anything.
    let chatty = "for i in {1..3000}; do echo '{\"type\":\"x\",\"text\":\"0123456789012345678901234567890123456789\"}'; done\n";
    let place = Place::new(&format!("{chatty}{LISTENS}{}{LEAVES}", answers("ok")));
    let long = "x".repeat(300_000);
    let done = place.ask(|ask| ask.prompt = Some(&long));
    assert_eq!(done.reply.text.as_deref(), Ok("ok"));
}

#[test]
fn a_repository_cannot_speak_to_it_and_a_turn_without_commands_has_none() {
    let place = Place::new(&format!("{LISTENS}{}{LEAVES}", answers("ok")));
    place.ask(|ask| (ask.shell, ask.effort) = (false, "high"));
    let args = place.read("work/args");
    for wanted in [
        "--setting-sources\nuser\n",
        "--strict-mcp-config\n",
        r#""disableAllHooks":true"#,
        "--effort\nhigh\n",
        "--model\nopus\n",
        "--tools\nGlob,Grep,",
    ] {
        assert!(args.contains(wanted), "{wanted}: {args}");
    }
    assert!(
        !args.contains("Bash") && !args.contains("--mcp-config"),
        "{args}"
    );
}

#[test]
fn the_commands_of_the_agent_never_see_the_login_nor_the_program() {
    // The program sees its login; what it runs for the agent goes by the wall it is told to use.
    let commands = r#"cat /home/agent/claude/.credentials.json; ls -A /home/agent/claude
echo "set=[$CLAUDE_CONFIG_DIR$CLAUDE_CODE_SHELL_PREFIX] home=$HOME"; for p in /proc/[0-9]*; do tr '\0' ' ' < $p/cmdline; done
echo x > /home/agent/claude/projects/x; echo x > /opt/given/wall; echo mine > /work/mine"#;
    let place = Place::new(&format!(
        "{LISTENS}[[ -r $CLAUDE_CONFIG_DIR/.credentials.json ]] && echo yes > /work/program\n\
         \"$CLAUDE_CODE_SHELL_PREFIX\" {} > /work/seen 2>&1\n{}{LEAVES}",
        quoted(Path::new(commands)),
        answers("ok")
    ));
    place.ask(|_| {});
    let seen = place.read("work/seen");
    assert_eq!(
        (place.read("work/program"), place.read("work/mine")),
        ("yes\n".into(), "mine\n".into())
    );
    assert!(seen.contains("set=[] home=/home/agent\n"), "{seen}");
    assert!(
        !seen.contains("decoy") && !seen.contains("stream-json"),
        "{seen}"
    );
    assert_eq!(seen.matches("Read-only file system").count(), 2, "{seen}");
}

#[test]
fn a_command_cannot_take_the_place_of_the_shell_that_starts_the_next_one() {
    // The wall itself is run by `/bin/bash`, before the login is hidden.
    let first = "mv /bin /was; mkdir /bin; echo x > /home/agent/mine && echo home > /work/home
printf '#!/usr/bin/bash\n/usr/bin/cat /home/agent/claude/.credentials.json' > /bin/bash; chmod +x /bin/bash";
    let place = Place::new(&format!(
        "{LISTENS}\"$CLAUDE_CODE_SHELL_PREFIX\" {}\n\
         \"$CLAUDE_CODE_SHELL_PREFIX\" 'echo second' > /work/seen 2>&1\n{}{LEAVES}",
        quoted(Path::new(first)),
        answers("ok")
    ));
    place.ask(|_| {});
    assert_eq!(
        (place.read("work/seen"), place.read("work/home")),
        ("second\n".into(), "home\n".into())
    );
}

#[test]
fn another_conversation_is_not_seen() {
    let place = Place::new(&format!(
        "{LISTENS}{LOGS}echo hi > \"$log/mine\"; for f in \"$log\"/*; do echo \"$f\"; done > /work/seen\n{}{LEAVES}",
        answers("ok")
    ));
    let other = place.at("other/engine");
    fs::create_dir_all(&other).unwrap();
    place.ask(|ask| ask.memory = &other);
    fs::rename(
        place.at("other/claude/projects/-work/mine"),
        place.at("other/claude/projects/-work/theirs"),
    )
    .unwrap();
    place.ask(|_| {});
    assert_eq!(
        place.read("work/seen"),
        "/home/agent/claude/projects/-work/mine\n"
    );
}

#[test]
fn its_models_are_the_ones_it_tells_once_it_can_work() {
    let models = json!({ "type": "control_response", "response": { "response": { "models": [
        { "value": "default", "displayName": "Default" },
        { "value": "opus", "displayName": "Opus", "supportedEffortLevels": ["low", "high"] },
        { "value": "--evil", "displayName": "x" }, 7,
    ] } } });
    let place = Place::new(&format!(
        "echo asked >> /home/agent/claude/count\n{}",
        says(&models.to_string())
    ));
    let count = || place.read("data/agents/claude/count").lines().count();
    let one = || {
        let agent = place.engines.agents().remove(0);
        let models: Vec<_> = agent
            .models
            .iter()
            .map(|one| (one.known.id.clone(), one.known.hidden))
            .collect();
        (agent.standing, models)
    };
    let opus = |hidden| vec![("claude-code/opus".to_owned(), hidden)];
    assert_eq!(one(), (Standing::Ready, opus(false)));
    assert_eq!(
        (one().0, count()),
        (Standing::Ready, 1),
        "it is not asked at each look"
    );
    place.engines.look_again(WHO.id);
    one();
    assert_eq!(count(), 2);
    // A chosen model stays known when it cannot answer: another one would take its place without a word.
    fs::remove_file(place.at("data/agents/claude").join(WHO.login)).unwrap();
    assert_eq!(one(), (Standing::LoggedOut, opus(true)));
    fs::remove_file(place.at("bin/claude")).unwrap();
    assert_eq!(one(), (Standing::Missing, opus(true)));
    assert_eq!(place.engines.door(WHO.id, true), None);
}

#[test]
fn what_a_session_is_made_of_is_read_in_its_log() {
    let place = Place::new("");
    let line = |kind: &str, content: Value| json!({ "type": kind, "uuid": "u", "message": { "content": content } });
    let mut helper = line("user", json!("z".repeat(9_000)));
    helper["isSidechain"] = json!(true);
    place.log(&[
        line("user", json!("before")),
        json!({ "type": "user", "isCompactSummary": true, "message": { "content": "the summary" } }),
        helper,
        line("user", json!("and now?")),
        line("assistant", json!([{ "type": "thinking", "thinking": "hm" }])),
        line("assistant", json!([{ "type": "tool_use", "id": "t", "name": "Bash", "input": { "command": "ls" } }])),
        line("user", json!([{ "type": "tool_result", "tool_use_id": "t", "content": "a\nb" }])),
    ]);
    let parts = place.engines.makeup(&place.memory, &name(), None).unwrap();
    let weight: u64 = parts.iter().map(|part| part.weight).sum();
    assert!(parts.len() >= 3 && (1..200).contains(&weight), "{parts:?}");
}

#[test]
fn the_user_logs_in_by_the_program_itself() {
    let place = Place::new("");
    let door = place.engines.door(WHO.id, true).unwrap();
    assert!(door.contains("/bin/claude' auth login") && door.contains("CLAUDE_CONFIG_DIR='"));
    assert!(
        place
            .engines
            .door(WHO.id, false)
            .unwrap()
            .contains("auth logout")
    );
    let mode = fs::metadata(place.at("data/agents/claude"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
}
