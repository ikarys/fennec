//! What is said with `#` and a name first: another session, a task, a fact to keep.

use std::sync::mpsc;

use serde_json::{Value, json};

use crate::tests::factory::board;
use crate::tests::place::{Place, log};

/// Says something, and gives the session that is shown then.
fn say(place: &Place, id: &str, text: &str) -> Value {
    place.act(id, "messages", &json!({ "text": text }))
}

/// What is answered to something that cannot be said there.
fn refused(place: &Place, id: &str, body: &Value) -> String {
    let refused = place.post(&format!("/api/conversations/{id}/messages"), body);
    assert_eq!(refused.status, 400, "{body}");
    refused.body["error"].as_str().unwrap().into()
}

/// How many sessions there are.
fn count(place: &Place) -> usize {
    let tree = place.get("/api/conversations").body;
    let sessions = |one: &Value| {
        let under = |one: &Value| one["under"].as_array().unwrap().len();
        let sessions = one["sessions"].as_array().unwrap();
        sessions.len() + sessions.iter().map(under).sum::<usize>()
    };
    tree["projects"]
        .as_array()
        .unwrap()
        .iter()
        .map(sessions)
        .sum()
}

#[test]
fn a_session_starts_beside_or_under_the_one_that_is_open() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.says("Hello.");
    place.talk(&id, "hello");
    for (typed, above) in [
        ("#session do it\nwell", ""),
        ("#sub do it\nwell", id.as_str()),
    ] {
        place.says("Done.");
        let made = say(&place, &id, typed);
        let new = made["id"].as_str().unwrap();
        assert_ne!(new, id);
        assert_eq!(made["above"], above);
        let c = place.rest(new);
        assert_eq!(log(&c), ["do it\nwell", "Done."]);
        assert_eq!(c["project"]["folder"], place.show(&id)["project"]["folder"]);
    }
    assert_eq!(log(&place.show(&id)), ["hello", "Hello."]);
    // It starts from these words alone.
    assert!(place.pasts().iter().all(Option::is_none));
}

#[test]
fn what_was_allowed_in_a_session_does_not_go_to_the_next_one() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.alter(&id, |c| {
        c.fenced = true;
        c.auto_file = true;
        c.allowed.insert("make".into());
    });
    place.says("Done.");
    let made = say(&place, &id, "#session do it");
    place.rest(made["id"].as_str().unwrap());
    place.alter(made["id"].as_str().unwrap(), |c| {
        assert!(!c.fenced && !c.auto_file && c.allowed.is_empty());
    });
}

#[test]
fn a_task_is_written_while_the_agent_works() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let (go, wait) = mpsc::channel::<()>();
    place.does(move |_, _| {
        wait.recv().unwrap();
        Ok("Done.".into())
    });
    say(&place, &id, "a page");
    let c = say(&place, &id, "#task water the plants");
    assert_eq!(c["id"], json!(id));
    assert_eq!(board(&place)[0].1.len(), 1);
    go.send(()).unwrap();
    let c = place.rest(&id);
    let told = "Added to your tasks: water the plants";
    assert_eq!(log(&c), ["a page", told, "Done."]);
    assert_eq!(c["title"], "a page");
    assert!(
        place
            .prompts()
            .iter()
            .all(|prompt| !prompt.contains("plants"))
    );
}

#[test]
fn a_fact_is_kept() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let c = say(&place, &id, "#remember short answers");
    assert!(log(&c)[0].ends_with("short answers"), "{c}");
}

#[test]
fn what_cannot_go_there_is_refused_and_leaves_nothing() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let text = |text: &str| json!({ "text": text });
    for name in ["session", "sub", "task", "remember"] {
        let said = refused(&place, &id, &text(&format!("#{name} ")));
        assert!(said.starts_with(&format!("Write #{name}, then ")), "{said}");
    }
    refused(&place, &id, &text("#session /gone"));
    refused(&place, &id, &text("#session #task x"));
    refused(
        &place,
        &id,
        &json!({ "text": "#task look", "files": ["a.png"] }),
    );
    let first = json!({ "source": "~/project", "text": "#task x" });
    assert_eq!(place.post("/api/conversations", &first).status, 400);
    assert_eq!(count(&place), 1);
    assert_eq!(log(&place.show(&id)), [""; 0]);
    // A title and a number are words like any other.
    place.says("I see.");
    let c = place.talk(&id, "#536 is broken");
    assert_eq!(log(&c), ["#536 is broken", "I see."]);
}
