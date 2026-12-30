//! Deciding about files, and the doors of the API.

use std::fs;

use serde_json::json;

use super::place::{Place, log};

#[test]
fn without_a_folder_the_files_are_shown_and_nothing_is_asked() {
    let place = Place::new();
    let id = place.conversation("");
    place.does(|work, _| {
        fs::write(work.join("a.txt"), "a\n").unwrap();
        Ok("ok".into())
    });
    let c = place.talk(&id, "go");
    assert_eq!(
        (&c["approval"]["count"], &c["approval"]["later"]),
        (&json!(1), &json!(true))
    );
    assert_ne!(c["standing"]["bucket"], "needs");
    let folder = c["approval"]["place"]["folder"].as_str().unwrap();
    assert!(folder.ends_with(&format!("{id}/work")), "{folder}");
    let refused = place.post(&format!("/api/conversations/{id}/accept"), &json!({}));
    assert_eq!(refused.status, 409);
}

#[test]
fn chosen_files_go_in_place_and_the_others_keep_waiting() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.does(|work, _| {
        fs::write(work.join("a.txt"), "two\n").unwrap();
        fs::write(work.join("b.txt"), "b\n").unwrap();
        Ok("ok".into())
    });
    place.talk(&id, "go");
    let done = place.act(&id, "accept", &json!({ "paths": ["b.txt"] }));
    assert_eq!(
        (&done["applied"], &done["said"]),
        (
            &json!(["b.txt"]),
            &json!("1 file put in ~/project. 1 file still waiting.")
        )
    );
    assert_eq!(
        fs::read_to_string(place.project().join("a.txt")).unwrap(),
        "one\n"
    );
    assert_eq!(place.show(&id)["approval"]["count"], 1);
    let gone = place.post(
        &format!("/api/conversations/{id}/accept"),
        &json!({ "paths": ["b.txt"] }),
    );
    assert_eq!(gone.status, 409);
    fs::write(place.project().join("a.txt"), "mine\n").unwrap();
    let done = place.act(&id, "accept", &json!({}));
    assert_eq!(
        (&done["conflicts"], &done["applied"]),
        (&json!(["a.txt"]), &json!([]))
    );
    assert_eq!(
        fs::read_to_string(place.project().join("a.txt")).unwrap(),
        "mine\n"
    );
}

#[test]
fn the_copy_follows_the_folder_until_something_waits() {
    let place = Place::new();
    let id = place.conversation("~/project");
    fs::write(place.project().join("late.txt"), "late").unwrap();
    fs::write(place.project().join(".env"), "KEY=1").unwrap();
    place.does(|work, _| {
        Ok(format!(
            "{} {}",
            work.join("late.txt").exists(),
            work.join(".env").exists()
        ))
    });
    let c = place.talk(&id, "look");
    assert_eq!((log(&c)[1], &c["approval"]), ("true false", &json!(null)));
}

#[test]
fn a_discard_drops_everything_and_keeps_the_repository_of_the_copy() {
    let place = Place::new();
    fs::create_dir(place.project().join(".git")).unwrap();
    fs::write(place.project().join(".git/HEAD"), "x").unwrap();
    let id = place.conversation("~/project");
    place.writes("b.txt", "b", "ok");
    let c = place.talk(&id, "go");
    assert!(c["approval"]["open"].as_bool().unwrap());
    let c = place.act(&id, "discard", &json!({}));
    assert_eq!(
        (&c["approval"], log(&c).last()),
        (&json!(null), Some(&"Its changes are gone."))
    );
    assert!(
        place.copy(&id, "work").join(".git/HEAD").exists()
            && !place.copy(&id, "work").join("b.txt").exists()
    );
}

#[test]
fn a_file_shows_its_changes_only_while_it_waits() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.writes("a.txt", "two\n", "ok");
    place.talk(&id, "go");
    let diff = place.get(&format!("/api/conversations/{id}/diff?path=a.txt"));
    assert!(
        diff.body["diff"]
            .as_str()
            .unwrap()
            .ends_with("-one\n+two\n")
    );
    assert_eq!(
        place
            .get(&format!("/api/conversations/{id}/diff?path=../state.json"))
            .status,
        404
    );
}

#[test]
fn other_sites_and_bad_requests_are_refused() {
    let place = Place::new();
    let json = ("Content-Type", "application/json");
    let post = |headers: &[_], body: &str| {
        place
            .request("POST", "/api/conversations", headers, Some(body.into()))
            .status
    };
    assert_eq!(post(&[json], "{}"), 201);
    assert_eq!(post(&[json, ("Origin", "https://evil.example")], "{}"), 403);
    assert_eq!(post(&[json, ("Host", "evil.example")], "{}"), 403);
    assert_eq!(post(&[("Content-Type", "text/plain")], "{}"), 415);
    assert_eq!(post(&[json], "{"), 400);
    assert_eq!(
        post(
            &[json],
            &format!(r#"{{"source": "{}"}}"#, "x".repeat(1024 * 1024))
        ),
        413
    );
    assert_eq!(post(&[json], r#"{"source": "/etc"}"#), 400);
    assert_eq!(place.get("/api/conversations/c_00000000").status, 404);
    assert_eq!(place.get("/api/nope").status, 404);
    assert_eq!(
        place.get("/api/folders?path=~/pro").body["folders"][0]["path"],
        "~/project"
    );
    assert_eq!(place.get("/api/status").body["model"], "script");
    assert!(place.get("/api/profile").body["timings"].is_array());
}
