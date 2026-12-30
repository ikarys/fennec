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
