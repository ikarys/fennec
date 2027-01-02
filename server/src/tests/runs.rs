//! What the user runs on their machine from the line, with `!`.

use std::fs;

use serde_json::{Value, json};

use super::place::{Place, log};

/// Types something in the line. Gives the status, and what is answered.
fn types(place: &Place, id: &str, text: &str) -> (u16, Value) {
    let path = format!("/api/conversations/{id}/messages");
    let answer = place.post(&path, &json!({ "text": text, "typed": true }));
    (answer.status, answer.body)
}

/// Types a command, and gives what its line in the log says once it ended.
fn runs(place: &Place, id: &str, text: &str) -> Value {
    assert_eq!(types(place, id, text).0, 200);
    let c = place.rest(id);
    c["messages"].as_array().unwrap().last().unwrap()["ran"].clone()
}

#[test]
fn a_typed_command_runs_in_the_folder_and_the_agent_reads_it_with_the_next_message_only() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let ran = runs(&place, &id, "!cat a.txt; echo two > a.txt; exit 3");
    assert_eq!(ran["output"], "one");
    assert_eq!(ran["end"], "exit code 3");
    assert_eq!(
        (&ran["failed"], &ran["terminal"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(ran["place"], "On your machine, in ~/project");
    assert_eq!(
        fs::read_to_string(place.project().join("a.txt")).unwrap(),
        "two\n"
    );
    // The agent was not called, and has the folder as it is now.
    assert!(place.prompts().is_empty());
    assert_eq!(
        fs::read_to_string(place.copy(&id, "work").join("a.txt")).unwrap(),
        "two\n"
    );
    for text in ["why?", "and then?"] {
        place.says("So.");
        place.talk(&id, text);
    }
    let prompts = place.prompts();
    assert!(prompts[0].contains("in ~/project. Take") && prompts[0].ends_with("why?"));
    assert!(prompts[0].contains("echo two > a.txt; exit 3\none\n[exit code 3]"));
    assert!(!prompts[1].contains("exit code"));
}

#[test]
fn what_waits_is_said_not_to_be_there() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.writes("b.txt", "new", "Made.");
    place.talk(&id, "make b");
    let ran = runs(&place, &id, "!ls");
    assert_eq!(ran["output"], "a.txt");
    assert_eq!(
        ran["place"],
        "On your machine, in ~/project, without the 1 file that waits"
    );
}

#[test]
fn a_text_that_was_not_typed_never_runs() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.says("No.");
    place.talk(&id, "!touch ran");
    assert!(!place.project().join("ran").exists());
    assert_eq!(log(&place.show(&id)), ["!touch ran", "No."]);
    // Neither is it put one key away from the line.
    place.alter(&id, |c| c.next = "\u{feff}!touch ran".into());
    assert_eq!(place.show(&id)["composer"]["next"], "");
}

#[test]
fn what_cannot_run_is_refused_and_leaves_nothing() {
    let place = Place::new();
    let id = place.conversation("~/project");
    for text in ["!", "!echo a\u{202e}b", "!echo \u{1b}[2K"] {
        assert_eq!(types(&place, &id, text).0, 400, "{text:?}");
    }
    let path = format!("/api/conversations/{id}/messages");
    let body = json!({ "text": "!ls", "typed": true, "files": [".fennec/files/a.txt"] });
    assert_eq!(place.post(&path, &body).status, 400);
    fs::rename(place.project(), place.project().with_extension("gone")).unwrap();
    assert_eq!(types(&place, &id, "!ls").0, 404);
    assert!(log(&place.show(&id)).is_empty());
}

#[test]
fn a_command_is_stopped_and_what_was_said_meanwhile_is_answered_at_its_end() {
    let place = Place::new();
    let id = place.conversation("~/project");
    types(&place, &id, "!echo first; sleep 60");
    place.until(&id, |c| c["live"].to_string().contains("first"));
    // One at a time.
    let (status, body) = types(&place, &id, "!ls");
    assert_eq!(status, 409, "{body}");
    place.act(&id, "stop", &json!({}));
    let c = place.rest(&id);
    let ran = &c["messages"][0]["ran"];
    assert_eq!(
        (&ran["output"], &ran["end"]),
        (&json!("first"), &json!("stopped before its end"))
    );
    place.says("Seen.");
    types(&place, &id, "!sleep 1; echo second");
    place.act(&id, "messages", &json!({ "text": "look" }));
    let c = place.until(&id, |c| log(c).contains(&"Seen."));
    assert_eq!(log(&c).last(), Some(&"Seen."));
    let told = place.prompts().concat();
    assert!(told.contains("second\n[done]") && told.ends_with("look"));
}

#[test]
fn one_that_wants_a_password_goes_to_the_terminal_and_the_agent_is_told_it_sees_nothing() {
    let place = Place::new();
    let id = place.conversation("~/project");
    // It asks for nothing and does nothing: only its name is looked at.
    let ran = runs(&place, &id, "!echo sudo");
    assert_eq!(ran["terminal"], true);
    assert_eq!(ran["output"], "");
    place.says("Ok.");
    place.talk(&id, "done");
    assert!(place.prompts()[0].contains("you do not see what it gives"));
}

#[test]
fn a_session_without_a_folder_runs_in_the_home() {
    let place = Place::new();
    let id = place.conversation("");
    let ran = runs(&place, &id, "!ls -d project");
    assert_eq!(ran["output"], "project");
    assert_eq!(ran["place"], "On your machine, in your home");
    assert_eq!(place.show(&id)["title"], "ls -d project");
}
