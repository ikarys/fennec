//! The tasks of the factory, from the words of the user to the tick.

use serde_json::{Value, json};

use crate::tests::factory::{board, hire, post};
use crate::tests::place::{Place, done};

/// A reader who agrees.
const OK: &str = r#"{"ok": true, "why": "fine"}"#;

/// Writes a task on the project, for nobody yet. Gives its id.
fn write(place: &Place, text: &str) -> String {
    let task = json!({ "project": place.project(), "text": text });
    let written = post(place, "tasks", &task);
    assert_eq!(written["work"], "");
    written["id"].as_str().unwrap().into()
}

/// Gives a task. Gives the id of what it starts.
fn give(place: &Place, task: &str, to: &str) -> String {
    let given = post(place, &format!("tasks/{task}/give"), &json!({ "to": to }));
    given["work"].as_str().unwrap().into()
}

/// The words of the only line of the only shelf.
fn only(place: &Place) -> (String, String) {
    let mut board = board(place);
    assert_eq!((board.len(), board[0].1.len()), (1, 1), "{board:?}");
    let (name, mut lines) = board.remove(0);
    (name, lines.remove(0))
}

/// The same, to compare.
fn shows(place: &Place, name: &str, label: &str) {
    assert_eq!(only(place), (name.to_owned(), label.to_owned()));
}

#[test]
fn a_task_waits_then_goes_to_an_agent_and_is_ticked_by_its_files() {
    let place = Place::new();
    let team = hire(&place);
    let task = write(&place, "say two\nin a.txt and b.txt");
    let place = place.restart();
    shows(&place, "project", "To do");
    place.does(|work, _| {
        std::fs::write(work.join("a.txt"), "two\n").unwrap();
        std::fs::write(work.join("b.txt"), "two\n").unwrap();
        Ok(done("says two"))
    });
    place.says(OK);
    let work = give(&place, &task, &team[2]);
    assert_eq!(place.rest(&work)["phase"], "done");
    let told = &place.prompts()[0];
    assert!(
        told.contains("say two\n\nin a.txt and b.txt"),
        "the note is told too: {told}"
    );
    shows(&place, "project", "Finished — decide");
    // It waits for the user: nobody else can have it, nor can it go elsewhere.
    let again = place.post(
        &format!("/api/factory/tasks/{task}/give"),
        &json!({ "to": team[1] }),
    );
    let moved = place.post(
        &format!("/api/factory/tasks/{task}"),
        &json!({ "project": "" }),
    );
    assert_eq!((again.status, moved.status), (409, 409));
    place.act(&work, "accept", &json!({ "paths": ["a.txt"] }));
    shows(&place, "project", "Finished — decide");
    place.act(&work, "accept", &json!({}));
    shows(&place, "Done", "Done");
    let again = place.post(
        &format!("/api/factory/tasks/{task}/give"),
        &json!({ "to": team[1] }),
    );
    assert_eq!(again.status, 409);
    post(
        &place,
        &format!("tasks/{task}/done"),
        &json!({ "on": false }),
    );
    shows(&place, "project", "Finished: tick it");
}

#[test]
fn a_session_never_ticks_its_task() {
    let place = Place::new();
    let task = write(&place, "say two");
    place.writes("a.txt", "two\n", "It says two.");
    let session = give(&place, &task, "session");
    place.rest(&session);
    let look = place.get("/api/factory").body;
    assert_eq!(look["you"], 1, "{look:#}");
    // It is a session like the others.
    assert_eq!(place.get("/api/conversations").body["works"], 0);
    assert_ne!(
        place.get("/api/conversations").body["projects"],
        Value::from(Vec::<Value>::new())
    );
    place.act(&session, "accept", &json!({}));
    shows(&place, "project", "In a session");
    place.act(&session, "remove", &json!({}));
    shows(&place, "project", "To do");
}

#[test]
fn a_task_goes_back_to_do_with_its_work_and_leaves_it_when_removed() {
    let place = Place::new();
    let team = hire(&place);
    post(&place, "halt", &json!({ "on": true }));
    let flow = place.team(|team| team.flows[1].id.clone());
    let task = write(&place, "say two");
    let work = give(&place, &task, &flow);
    shows(&place, "project", "The factory is paused");
    post(&place, &format!("works/{work}/remove"), &json!({}));
    shows(&place, "project", "To do");
    let work = give(&place, &task, &team[1]);
    post(&place, &format!("tasks/{task}/remove"), &json!({}));
    let line = place.get("/api/factory").body["board"][0]["lines"][0].clone();
    assert_eq!(
        (&line["task"], &line["id"]),
        (&"".into(), &work.as_str().into())
    );
}

#[test]
fn what_cannot_be_written_or_given_leaves_nothing() {
    let place = Place::new();
    let team = hire(&place);
    let refused = |body: Value| place.post("/api/factory/tasks", &body).status;
    let project = place.project();
    assert_eq!(refused(json!({ "project": project, "text": " \n" })), 409);
    // Outside of the home of the user.
    assert_eq!(refused(json!({ "project": "/etc", "text": "read" })), 400);
    for to in ["nobody", "/gone"] {
        assert!(refused(json!({ "project": project, "text": "read", "to": to })) >= 400);
    }
    let unknown = json!({ "project": project, "text": "/nothing", "to": "session" });
    assert!(refused(unknown) >= 400);
    assert_eq!(board(&place), []);
    let task = write(&place, "read");
    post(
        &place,
        &format!("agents/{}/on", team[1]),
        &json!({ "on": false }),
    );
    let given = place.post(
        &format!("/api/factory/tasks/{task}/give"),
        &json!({ "to": team[1] }),
    );
    let moved = place.post(
        &format!("/api/factory/tasks/{task}"),
        &json!({ "project": "/etc" }),
    );
    let unnamed = place.post(
        &format!("/api/factory/tasks/{task}"),
        &json!({ "title": " " }),
    );
    let gone = place.post("/api/factory/tasks/t99/done", &json!({ "on": true }));
    assert_eq!(
        (given.status, moved.status, unnamed.status, gone.status),
        (409, 400, 409, 409)
    );
    shows(&place, "project", "To do");
    let words = json!({ "title": "read it", "note": "twice", "project": "" });
    post(&place, &format!("tasks/{task}"), &words);
    let sheet = place.get(&format!("/api/factory?task={task}")).body["task"].clone();
    assert_eq!(
        (&sheet["title"], &sheet["note"], &sheet["folder"]),
        (&"read it".into(), &"twice".into(), &"".into())
    );
    shows(&place, "No folder", "To do");
}
