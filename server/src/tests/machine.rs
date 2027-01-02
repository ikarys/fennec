//! What runs on the machine of the user: the commands the agent asks for, and the terminal of a session.

use std::fs;
use std::net::TcpStream;
use std::time::Duration;

use fennec_core::view::models::Standing;
use fennec_engine::protocol::Report;
use serde_json::{Value, json};
use tungstenite::client::IntoClientRequest;
use tungstenite::{Message, WebSocket};

use super::place::Place;
use super::settings::helper;
use crate::engine::Hear;

/// Asks for a command, as the agent does. Gives what it reads.
fn asks(hear: &mut Hear, command: &str) -> Value {
    hear(Report::Step {
        text: format!("run_on_machine {command}"),
    });
    let args = json!({ "command": command, "why": "to see" });
    hear(Report::Call {
        tool: "run_on_machine".into(),
        args: args.as_object().unwrap().clone(),
    })
    .unwrap()
}

/// The next turn asks for these commands, and answers what it read of them.
fn will_ask(place: &Place, commands: &'static [&'static str]) {
    place.tells(move |_, hear, _| {
        let read: Vec<Value> = commands.iter().map(|one| asks(hear, one)).collect();
        Ok(json!({ "read": read }).to_string())
    });
}

/// Waits for a command to be asked. Gives it as the page gets it.
pub fn asked(place: &Place, id: &str) -> Value {
    let c = place.until(id, |c| c["live"]["asks"].is_object());
    c["live"]["asks"].clone()
}

/// Gives a word for a command.
pub fn say(place: &Place, id: &str, errand: &Value, word: &str) -> (u16, Value) {
    let path = format!("/api/conversations/{id}/errand");
    let answer = place.post(&path, &json!({ "number": errand["number"], "word": word }));
    (answer.status, answer.body)
}

/// What the agent read, once its turn is over.
pub fn read(place: &Place, id: &str) -> Vec<Value> {
    let c = place.rest(id);
    let last = c["messages"].as_array().unwrap().last().unwrap().clone();
    let read: Value = serde_json::from_str(last["text"].as_str().unwrap()).unwrap();
    read["read"].as_array().unwrap().clone()
}

/// Sends a message without waiting for its answer.
pub fn talk(place: &Place, id: &str) {
    place.act(id, "messages", &json!({ "text": "go" }));
}

#[test]
fn a_command_runs_in_the_folder_once_allowed_and_the_agent_reads_it() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.tells(|work, hear, _| {
        let read = asks(hear, "cat a.txt; echo two > a.txt; ls /work; exit 3");
        // What it changed in the folder is in the copy already.
        let now = fs::read_to_string(work.join("a.txt")).unwrap();
        Ok(json!({ "read": [read, now] }).to_string())
    });
    talk(&place, &id);
    let errand = asked(&place, &id);
    let work = place.copy(&id, "work").display().to_string();
    let command = format!("cat a.txt; echo two > a.txt; ls {work}; exit 3");
    assert_eq!(
        (&errand["command"], &errand["why"]),
        (&json!(command), &json!("to see"))
    );
    assert_eq!(place.show(&id)["live"]["line"], "Waiting for your word");
    assert_eq!(
        fs::read_to_string(place.project().join("a.txt")).unwrap(),
        "one\n"
    );
    let other = json!({ "number": 99 });
    assert_eq!(
        say(&place, &id, &other, "run").0,
        409,
        "not the one that is shown"
    );
    assert_eq!(say(&place, &id, &errand, "run").0, 200);
    let read = read(&place, &id);
    assert_eq!(read[0]["text"], "one\na.txt\n[exit code 3]");
    assert_eq!((&read[0]["exit"], &read[1]), (&json!(3), &json!("two\n")));
    assert_eq!(say(&place, &id, &errand, "run").0, 409, "once is once");
}

#[test]
fn a_refusal_a_stop_and_a_command_that_hides_something_run_nothing() {
    let place = Place::new();
    let id = place.conversation("~/project");
    will_ask(&place, &["touch no", "touch no\u{1b}[8m", " "]);
    talk(&place, &id);
    assert_eq!(say(&place, &id, &asked(&place, &id), "refuse").0, 200);
    let read = read(&place, &id);
    assert!(read.iter().all(|one| one["failed"] == true));
    assert!(read[0]["text"].as_str().unwrap().contains("refused"));

    will_ask(&place, &["touch no"]);
    talk(&place, &id);
    let errand = asked(&place, &id);
    place.act(&id, "stop", &json!({}));
    place.rest(&id);
    assert_eq!(say(&place, &id, &errand, "run").0, 409);
    assert!(!place.project().join("no").exists());
}

#[test]
fn the_same_command_is_allowed_for_the_session_only_when_the_agent_cannot_change_it() {
    let place = Place::new();
    let id = place.conversation("~/project");
    will_ask(&place, &["echo a >> log", "echo a >> log", "echo b >> log"]);
    talk(&place, &id);
    assert_eq!(say(&place, &id, &asked(&place, &id), "session").0, 200);
    let next = place.until(&id, |c| c["live"]["asks"]["command"] == "echo b >> log");
    let next = &next["live"]["asks"];
    assert_eq!(next["repeats"], true);
    assert_eq!(say(&place, &id, next, "refuse").0, 200);
    place.rest(&id);
    let log = fs::read_to_string(place.project().join("log")).unwrap();
    assert_eq!(log, "a\na\n");

    // A file of the agent: what it does can change after the word was given.
    will_ask(&place, &["bash /work/x.sh"]);
    talk(&place, &id);
    let errand = asked(&place, &id);
    assert_eq!(errand["repeats"], false);
    assert_eq!(say(&place, &id, &errand, "session").0, 400);
    assert_eq!(say(&place, &id, &errand, "refuse").0, 200);
    place.rest(&id);

    // The files of the agent go in the folder by themselves: what was allowed is asked again.
    place.act(&id, "settings", &json!({ "filing": "session" }));
    will_ask(&place, &["echo a >> log"]);
    talk(&place, &id);
    let errand = asked(&place, &id);
    assert_eq!(errand["repeats"], false);
    assert_eq!(say(&place, &id, &errand, "refuse").0, 200);
    place.rest(&id);
}

#[test]
fn the_same_programs_run_again_with_other_arguments_until_the_user_takes_it_back() {
    let place = Place::new();
    let id = place.conversation("~/project");
    will_ask(
        &place,
        &["echo one | head -1", "echo two | head -2", "cat a.txt"],
    );
    talk(&place, &id);
    let errand = asked(&place, &id);
    assert_eq!(
        (&errand["programs"], &errand["all"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(say(&place, &id, &errand, "programs").0, 200);
    // Same programs, other arguments: no card. Another program: asked again.
    let next = place.until(&id, |c| c["live"]["asks"]["command"] == "cat a.txt");
    let next = &next["live"]["asks"];
    assert_eq!(next["programs"], true);
    assert_eq!(say(&place, &id, next, "programs").0, 200);
    let read = read(&place, &id);
    assert_eq!(read[1]["text"], "two\n[done]");
    assert_eq!(read[2]["text"], "one\n[done]");

    // A program hidden in an argument is not a program of its own.
    will_ask(&place, &["echo $(ls)"]);
    talk(&place, &id);
    let errand = asked(&place, &id);
    assert_eq!(errand["programs"], false);
    assert_eq!(say(&place, &id, &errand, "programs").0, 400);
    assert_eq!(say(&place, &id, &errand, "refuse").0, 200);
    place.rest(&id);

    // What was allowed by its programs runs again, without a card.
    will_ask(&place, &["cat a.txt"]);
    talk(&place, &id);
    place.rest(&id);
    assert_eq!(
        crate::tests::machine::read(&place, &id)[0]["text"],
        "one\n[done]"
    );
}

#[test]
fn every_command_runs_without_asking_for_the_session_except_a_password() {
    let place = Place::new();
    let id = place.conversation("~/project");
    will_ask(&place, &["echo a >> log", "echo b >> log"]);
    talk(&place, &id);
    let errand = asked(&place, &id);
    assert_eq!(errand["all"], true);
    assert_eq!(say(&place, &id, &errand, "all").0, 200);
    let read = read(&place, &id);
    assert_eq!(read.len(), 2);
    assert_eq!(
        fs::read_to_string(place.project().join("log")).unwrap(),
        "a\nb\n"
    );

    will_ask(&place, &["sudo ls"]);
    talk(&place, &id);
    let errand = asked(&place, &id);
    assert_eq!(
        (&errand["by_hand"], &errand["all"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(say(&place, &id, &errand, "all").0, 400);
    assert_eq!(say(&place, &id, &errand, "refuse").0, 200);
    place.rest(&id);

    place.act(&id, "settings", &json!({ "leave": "ask" }));
    will_ask(&place, &["echo c >> log"]);
    talk(&place, &id);
    assert_eq!(say(&place, &id, &asked(&place, &id), "refuse").0, 200);
    place.rest(&id);
    assert_eq!(
        fs::read_to_string(place.project().join("log")).unwrap(),
        "a\nb\n"
    );
}

#[test]
fn once_allowed_what_is_without_risk_runs_without_asking_until_the_user_takes_it_back() {
    let place = Place::new();
    let id = place.conversation("~/project");
    assert_eq!(place.show(&id)["leave"], json!([]));
    will_ask(
        &place,
        &["echo a >> log", "cat log; echo b >> log; echo x > ../out"],
    );
    talk(&place, &id);
    let errand = asked(&place, &id);
    assert_eq!(errand["fences"], true);
    assert_eq!(say(&place, &id, &errand, "fence").0, 200);
    let read = read(&place, &id);
    let fenced = read[1]["text"].as_str().unwrap();
    assert!(fenced.starts_with("a\n") && fenced.contains("[fenced: "));
    let log = fs::read_to_string(place.project().join("log")).unwrap();
    assert_eq!(log, "a\nb\n");
    assert!(!place.project().join("../out").exists());

    // What needs more is asked, and so is a password.
    place.tells(|_, hear, _| {
        let args = json!({ "command": "echo x > ../out", "why": "elsewhere", "beyond": true });
        hear(Report::Call {
            tool: "run_on_machine".into(),
            args: args.as_object().unwrap().clone(),
        });
        asks(hear, "sudo ls");
        Ok("done".into())
    });
    talk(&place, &id);
    let errand = asked(&place, &id);
    assert_eq!(
        (&errand["why"], &errand["fences"]),
        (&json!("elsewhere"), &json!(false))
    );
    assert_eq!(say(&place, &id, &errand, "run").0, 200);
    let next = place.until(&id, |c| c["live"]["asks"]["by_hand"] == true);
    assert_eq!(say(&place, &id, &next["live"]["asks"], "fence").0, 400);
    assert_eq!(say(&place, &id, &next["live"]["asks"], "refuse").0, 200);
    place.rest(&id);
    assert!(place.project().join("../out").exists());

    let shown = place.act(&id, "settings", &json!({ "leave": "ask" }));
    assert_eq!(shown["leave"], json!([]));
    will_ask(&place, &["echo c >> log"]);
    talk(&place, &id);
    assert_eq!(say(&place, &id, &asked(&place, &id), "refuse").0, 200);
    place.rest(&id);
}

#[test]
fn a_command_that_wants_a_password_goes_to_the_terminal_and_the_agent_does_not_see_it() {
    let place = Place::new();
    let id = place.conversation("~/project");
    // No password is asked: the program does not exist there.
    will_ask(&place, &["echo secret; ./none/sudo ls"]);
    talk(&place, &id);
    let errand = asked(&place, &id);
    assert_eq!(errand["by_hand"], true);
    assert_eq!(say(&place, &id, &errand, "run").0, 400);
    assert_eq!(say(&place, &id, &errand, "terminal").0, 200);
    let read = read(&place, &id);
    assert!(!read[0].to_string().contains("secret"));
    assert!(shows(&mut open(&place, &id, true).unwrap(), "\rsecret").contains("none/sudo"));
}

#[test]
fn the_tool_is_only_lent_where_the_user_is() {
    let place = Place::new();
    place.says("hi");
    place.talk(&place.conversation(""), "hello");
    assert_eq!(place.lent().last().unwrap(), &["run_on_machine"]);
}

/// A page on a terminal.
pub type Page = WebSocket<TcpStream>;

/// Opens the terminal of a session, with the key or without. Else gives the status of the refusal.
fn open(place: &Place, id: &str, known: bool) -> Result<Page, u16> {
    let key = if known { place.key() } else { "none" };
    open_at(place, &format!("conversations/{id}"), key)
}

/// Opens a terminal with this key. Else gives the status of the refusal.
pub fn open_at(place: &Place, of: &str, key: &str) -> Result<Page, u16> {
    let port = place.port;
    let url = format!("ws://127.0.0.1:{port}/api/{of}/terminal?key={key}");
    let request = url.into_client_request().unwrap();
    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    // A test that waits for what never shows fails.
    let patience = Some(Duration::from_secs(10));
    stream.set_read_timeout(patience).unwrap();
    match tungstenite::client(request, stream) {
        Ok((page, _)) => Ok(page),
        Err(tungstenite::HandshakeError::Failure(tungstenite::Error::Http(answer))) => {
            Err(answer.status().as_u16())
        }
        Err(other) => panic!("{other}"),
    }
}

/// Reads a terminal until it shows something.
pub fn shows(page: &mut Page, wanted: &str) -> String {
    let mut text = String::new();
    while !text.contains(wanted) {
        match page.read() {
            Ok(Message::Binary(piece)) => text += &String::from_utf8_lossy(&piece),
            other => panic!("{other:?} instead of {wanted:?} after {text:?}"),
        }
    }
    text
}

#[test]
fn a_block_runs_in_the_terminal_that_a_page_shows_types_in_and_finds_again() {
    let place = Place::new();
    let id = place.conversation("~/project");
    fs::write(place.copy(&id, "work").join("x.sh"), "echo from the copy").unwrap();
    place.act(
        &id,
        "terminal",
        &json!({ "text": "$ cat a.txt\none\n$ bash /work/x.sh" }),
    );
    let mut page = open(&place, &id, true).unwrap();
    assert!(shows(&mut page, "\nfrom the copy").contains("\rone"));
    page.send(Message::text(r#"{"cols":57,"rows":9}"#)).unwrap();
    page.send(Message::binary(&b"stty size\r"[..])).unwrap();
    shows(&mut page, "9 57");
    drop(page);
    let mut page = open(&place, &id, true).unwrap();
    shows(&mut page, "9 57");
    page.send(Message::binary(&b"exit\r"[..])).unwrap();
    while !matches!(page.read(), Ok(Message::Close(_)) | Err(_)) {}
    // The next one is new.
    let mut page = open(&place, &id, true).unwrap();
    page.send(Message::binary(&b"echo $((40+2))\r"[..]))
        .unwrap();
    assert!(!shows(&mut page, "42").contains("9 57"));
}

#[test]
fn a_terminal_is_for_the_page_alone() {
    let place = Place::new();
    let id = place.conversation("");
    assert_eq!(open(&place, &id, false).unwrap_err(), 401);
    let path = format!("/api/conversations/{id}/terminal");
    let foreign = [("Origin", "http://evil.example")];
    assert_eq!(place.request("GET", &path, &foreign, None).status, 403);
    assert_eq!(open(&place, "c_none", true).unwrap_err(), 404);
    let hides = json!({ "text": "ls\u{1b}[201~" });
    assert_eq!(place.post(&path, &hides).status, 400);
}

#[test]
fn the_user_logs_in_to_an_agent_in_a_terminal_that_says_what_went_wrong_before_it_closes() {
    let place = Place::new();
    assert_eq!(
        open_at(&place, "settings/agents/helper/in", place.key()).unwrap_err(),
        404
    );
    place.has_agent(helper(Standing::LoggedOut));
    for (path, key, status) in [
        ("settings/agents/helper/in", "none", 401),
        ("settings/agents/helper/up", place.key(), 404),
        ("settings/agents/other/in", place.key(), 404),
    ] {
        assert_eq!(open_at(&place, path, key).unwrap_err(), status, "{path}");
    }
    let mut page = open_at(&place, "settings/agents/helper/in", place.key()).unwrap();
    assert!(shows(&mut page, "Press a key").contains("helper 42"));
    page.send(Message::binary(&b"x"[..])).unwrap();
    while !matches!(page.read(), Ok(Message::Close(_)) | Err(_)) {}
}
