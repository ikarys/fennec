//! What the user does to keep their sessions in order: name them, put them away, delete them.

use std::sync::mpsc;

use serde_json::{Value, json};

use super::place::Place;

/// The ids of the sessions a query of the tree gives, whatever their project.
fn listed(place: &Place, query: &str) -> Vec<String> {
    let tree = place.get(&format!("/api/conversations?{query}")).body;
    let projects = tree["projects"].as_array().unwrap().iter();
    let sessions = projects.flat_map(|project| project["sessions"].as_array().unwrap());
    let ids = sessions.map(|one| one["id"].as_str().unwrap().to_owned());
    ids.collect()
}

/// Asks for something that must be refused with this status.
fn refused(place: &Place, id: &str, action: &str, body: &Value) -> u16 {
    let answer = place.post(&format!("/api/conversations/{id}/{action}"), body);
    assert!(answer.body["error"].is_string(), "{action}: {answer:?}");
    answer.status
}

#[test]
fn a_name_stays_and_is_no_news() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let before = place.show(&id)["updated"].clone();
    let c = place.act(&id, "settings", &json!({ "title": " The door " }));
    assert_eq!((&c["title"], &c["updated"]), (&json!("The door"), &before));
    assert_eq!(
        refused(&place, &id, "settings", &json!({ "title": " " })),
        409
    );
    place.says("Done.");
    place.talk(&id, "Paint it blue");
    let place = place.restart();
    assert_eq!(place.show(&id)["title"], "The door");
}

#[test]
fn a_session_put_away_comes_back_with_the_next_word() {
    let place = Place::new();
    let (id, other) = (
        place.conversation("~/project"),
        place.conversation("~/project"),
    );
    place.writes("b.txt", "new\n", "done");
    place.talk(&id, "Paint the door");
    let c = place.act(&id, "settings", &json!({ "archived": true }));
    assert_eq!(c["care"]["archived"], true);
    let place = place.restart();
    assert_eq!(listed(&place, ""), [other.as_str()]);
    assert_eq!(listed(&place, "only=archived"), [id.as_str()]);
    assert_eq!(listed(&place, "find=door"), [id.as_str()]);
    assert_eq!(place.get("/api/conversations").body["you"], 0);
    assert_eq!(place.show(&other)["heads"], json!([]));

    place.act(&id, "settings", &json!({ "archived": false }));
    assert_eq!(listed(&place, "").len(), 2);
    place.act(&id, "settings", &json!({ "archived": true }));
    place.says("Red it is.");
    let c = place.talk(&id, "In red");
    assert_eq!(c["care"]["archived"], false);
    assert_eq!(listed(&place, "").len(), 2);
}

#[test]
fn a_deleted_session_leaves_nothing_but_the_folder_of_the_user() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.writes("b.txt", "new\n", "done");
    let c = place.talk(&id, "Paint the door");
    assert!(c["care"]["loss"].as_str().unwrap().contains("1 file"));
    let files = || std::fs::read_dir(place.project()).unwrap().count();
    let before = files();
    let answer = place.post(&format!("/api/conversations/{id}/remove"), &json!({}));
    assert_eq!(answer.status, 200, "{answer:?}");
    assert!(!place.copy(&id, "").exists());
    assert_eq!(files(), before);
    assert_eq!(listed(&place, "find=door"), Vec::<String>::new());
    let place = place.restart();
    assert_eq!(place.get(&format!("/api/conversations/{id}")).status, 404);
}

#[test]
fn one_that_works_is_neither_put_away_nor_deleted() {
    let place = Place::new();
    let id = place.conversation("");
    let (go, wait) = mpsc::channel::<()>();
    place.does(move |_, _| {
        wait.recv().unwrap();
        Ok("Done.".into())
    });
    let c = place.act(&id, "messages", &json!({ "text": "do it" }));
    assert_ne!(c["care"]["held"], "");
    let away = json!({ "archived": true });
    assert_eq!(refused(&place, &id, "settings", &away), 409);
    assert_eq!(refused(&place, &id, "remove", &json!({})), 409);
    go.send(()).unwrap();
    assert_eq!(place.rest(&id)["care"]["held"], "");
    place.act(&id, "settings", &away);
}

/// What the settings show of the sessions.
const SESSIONS: &str = "/api/settings/sessions";

#[test]
fn the_sessions_are_weighed_the_largest_first() {
    let place = Place::new();
    let (small, large) = (place.conversation(""), place.conversation(""));
    std::fs::write(place.copy(&large, "work").join("model"), vec![1; 3 << 20]).unwrap();
    // The same file under a second name takes no more room.
    let twice = place.copy(&large, "base").join("model");
    std::fs::hard_link(place.copy(&large, "work").join("model"), twice).unwrap();
    let view = place.get(SESSIONS).body;
    assert_eq!(
        (&view["count"], &view["archived"], &view["foot"]),
        (&json!("2 sessions"), &json!("0 archived"), &json!(""))
    );
    let rows = view["rows"].as_array().unwrap();
    assert_eq!(
        (&rows[0]["id"], &rows[1]["id"]),
        (&json!(large), &json!(small))
    );
    assert_eq!(rows[0]["size"], "3.0 MB");
}

#[test]
fn several_sessions_go_at_once_and_one_that_works_stays() {
    let place = Place::new();
    let project = place.conversation("~/project");
    let (gone, busy) = (place.conversation(""), place.conversation(""));
    place.writes("b.txt", "new\n", "done");
    place.talk(&project, "Paint the door");
    let (go, wait) = mpsc::channel::<()>();
    place.does(move |_, _| {
        wait.recv().unwrap();
        Ok("Done.".into())
    });
    place.act(&busy, "messages", &json!({ "text": "do it" }));

    let all = json!({ "ids": [project, gone, busy, "c_nope"] });
    let toll = place.post(&format!("{SESSIONS}/toll"), &all).body;
    assert_eq!(toll["count"], "3 sessions");
    assert!(toll["loss"].as_str().unwrap().contains("1 file"));

    let files = || std::fs::read_dir(place.project()).unwrap().count();
    let before = files();
    let sweep = json!({ "do": "remove", "ids": all["ids"] });
    let left = place.post(SESSIONS, &sweep).body;
    assert_eq!(left["count"], "1 session");
    assert_eq!(left["rows"][0]["id"], json!(busy));
    assert_ne!(left["rows"][0]["held"], "");
    let said = left["said"].as_str().unwrap();
    assert!(
        said.contains("do it") && said.contains("stop it first"),
        "{said}"
    );
    assert!(!place.copy(&project, "").exists() && !place.copy(&gone, "").exists());
    assert_eq!(files(), before);

    go.send(()).unwrap();
    place.rest(&busy);
    let sweep = json!({ "do": "archive", "ids": [busy] });
    let left = place.post(SESSIONS, &sweep).body;
    assert_eq!(
        (&left["archived"], &left["said"]),
        (&json!("1 archived"), &json!(""))
    );
}
