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
fn what_is_done_is_put_out_of_sight_and_stays() {
    let place = Place::new();
    hire(&place);
    let (old, open) = (write(&place, "say two"), write(&place, "say three"));
    post(&place, &format!("tasks/{old}/done"), &json!({ "on": true }));
    assert_eq!(board(&place).len(), 2);
    let elsewhere = place.post("/api/factory/tasks/clear", &json!({ "project": "/etc" }));
    assert_eq!((elsewhere.status, board(&place).len()), (404, 2));
    post(
        &place,
        "tasks/clear",
        &json!({ "project": place.project() }),
    );
    let place = place.restart();
    shows(&place, "project", "To do");
    let sheet = place.get(&format!("/api/factory?task={old}")).body;
    assert_eq!(sheet["task"]["title"], "say two", "nothing is removed");
    post(
        &place,
        &format!("tasks/{open}/done"),
        &json!({ "on": true }),
    );
    shows(&place, "Done", "Done");
    post(&place, "tasks/clear", &json!({}));
    assert!(board(&place).is_empty());
}

#[test]
fn a_list_is_shown_then_written_as_one_task_for_each_item() {
    let place = Place::new();
    let text = "# Cart\n- [ ] fix the total\n  with the tax\n- [x] old\n- [ ] empty it";
    let shown = post(&place, "tasks/split", &json!({ "text": text }));
    let titles = json!(["fix the total", "empty it"]);
    assert_eq!(
        (&shown["act"], &shown["titles"]),
        (&"Add 2 tasks".into(), &titles)
    );
    assert!(board(&place).is_empty(), "to look at it writes nothing");
    let each = |project: Value, text: &str| {
        let list = json!({ "project": project, "text": text });
        place.post("/api/factory/tasks/each", &list).status
    };
    assert_eq!(
        (each("/etc".into(), text), each("".into(), "no list")),
        (400, 409)
    );
    assert!(board(&place).is_empty());
    assert_eq!(each(json!(place.project()), text), 200);
    let sheet = place.get("/api/factory?task=t1").body["task"].clone();
    assert_eq!(
        (&sheet["title"], &sheet["note"]),
        (&"fix the total".into(), &"with the tax\n\nCart".into())
    );
    assert_eq!(board(&place)[0].1.len(), 2);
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

/// The cards of a column, as labels, and the keys of the columns the first one can go to.
fn column(place: &Place, key: &str) -> (Vec<String>, Vec<String>) {
    let look = place.get("/api/factory?columns=true").body;
    assert_eq!(look["board"], json!([]));
    let texts = |list: &Value| -> Vec<String> { serde_json::from_value(list.clone()).unwrap() };
    let columns = look["kanban"]["columns"].as_array().unwrap();
    let cards = &columns.iter().find(|one| one["key"] == key).unwrap()["cards"];
    let labels = cards.as_array().unwrap().iter();
    let labels = labels.map(|card| card["label"].as_str().unwrap().to_owned());
    (
        labels.collect(),
        cards
            .get(0)
            .map_or_else(Vec::new, |card| texts(&card["to"])),
    )
}

/// Drops a task on a column. Gives the status, and the id of what it starts.
fn drop_on(place: &Place, task: &str, column: &str) -> (u16, String) {
    let path = format!("/api/factory/tasks/{task}/drop");
    let dropped = place.post(&path, &json!({ "column": column }));
    let work = dropped.body["work"].as_str().unwrap_or_default().to_owned();
    (dropped.status, work)
}

#[test]
fn a_card_dropped_on_a_column_goes_to_the_first_one_free() {
    let place = Place::new();
    let team = hire(&place);
    post(&place, "halt", &json!({ "on": true }));
    let pool = post(&place, "columns", &json!({ "takers": [team[2], team[3]] }));
    let pool = pool["id"].as_str().unwrap().to_owned();
    let (one, two) = (write(&place, "one"), write(&place, "two"));
    assert_eq!(column(&place, "todo").1, [&pool, "way", "done"]);
    let (_, first) = drop_on(&place, &one, &pool);
    let (_, second) = drop_on(&place, &two, &pool);
    let place = place.restart();
    let works = || place.works();
    let who = |id: &str| {
        let work = works().into_iter().find(|c| c.id == id).unwrap();
        work.job.unwrap().team[0].id.clone()
    };
    assert_eq!(
        (who(&first), who(&second)),
        (team[2].clone(), team[3].clone())
    );
    assert_eq!(column(&place, &pool).0.len(), 2);
    // Taken back before anybody began: its work leaves with it.
    assert_eq!(drop_on(&place, &one, "todo").0, 200);
    assert!(works().iter().all(|c| c.id != first));
    assert_eq!(column(&place, "todo").0, ["To do"]);
    assert_eq!(drop_on(&place, &one, "done").0, 200);
    assert_eq!(
        column(&place, "done"),
        (vec!["Done".into()], vec!["todo".into()])
    );
    // What nobody gathers any more is under way with the rest.
    post(&place, &format!("columns/{pool}/remove"), &json!({}));
    assert_eq!(column(&place, "way").0.len(), 1);
}

#[test]
fn a_column_only_takes_what_it_can() {
    let place = Place::new();
    let team = hire(&place);
    let add = |takers: Value| place.post("/api/factory/columns", &json!({ "takers": takers }));
    assert_eq!(add(json!([])).status, 409);
    assert!(add(json!(["nobody"])).status >= 400);
    let mine = add(json!([team[1]])).body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let gone = place.post("/api/factory/columns/k99", &json!({ "takers": [team[1]] }));
    assert_eq!(gone.status, 409);
    let task = write(&place, "one");
    for column in ["you", "way", "todo", "k99", ""] {
        assert_eq!(drop_on(&place, &task, column).0, 409, "{column}");
    }
    post(
        &place,
        &format!("agents/{}/on", team[1]),
        &json!({ "on": false }),
    );
    assert_eq!(drop_on(&place, &task, &mine).0, 409);
    assert_eq!(column(&place, "todo").0, ["To do"]);
}

#[test]
fn what_is_set_aside_is_done_only_when_the_user_says_so() {
    let place = Place::new();
    let team = hire(&place);
    let task = write(&place, "say two");
    for (body, shelf, label) in [
        (json!({}), "project", "To do"),
        (json!({ "done": true }), "Done", "Done"),
    ] {
        place.writes("a.txt", "two\n", done("says two"));
        place.says(OK);
        let work = give(&place, &task, &team[2]);
        assert_eq!(place.rest(&work)["has_task"], true);
        place.act(&work, "discard", &body);
        let board = board(&place);
        let lines = &board.iter().find(|(name, _)| name == shelf).unwrap().1;
        assert_eq!(lines[0], label, "{board:?}");
    }
}

#[test]
fn a_task_given_while_another_runs_says_that_it_waits() {
    let place = Place::new();
    let team = hire(&place);
    post(&place, "at-once", &json!({ "works": 1 }));
    let (first, second) = (write(&place, "First"), write(&place, "Second"));
    let (go, goes) = std::sync::mpsc::channel::<()>();
    place.does(move |_, _| {
        goes.recv().unwrap();
        Ok(done("one"))
    });
    place.says(OK);
    let to = json!({ "to": team[2] });
    let given = post(&place, &format!("tasks/{first}/give"), &to);
    assert_eq!(given["waits"], "");
    let work = given["work"].as_str().unwrap();
    place.until(work, |c| c["phase"] == "working");
    place.says(done("two"));
    place.says(OK);
    let given = post(&place, &format!("tasks/{second}/give"), &to);
    assert_eq!(given["waits"], "In line, after \"First\"");
    go.send(()).unwrap();
    assert_eq!(place.rest(given["work"].as_str().unwrap())["phase"], "done");
}
