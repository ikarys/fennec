//! A session prepared from another one: asked for, looked at, changed, started or removed.

use serde_json::{Value, json};

use super::place::{Place, done, log, plan};

/// What the agent answers when it is asked for another session.
const SESSION: &str = "It is ready.\n```json\n{\"session\": {\"title\": \"Loyalty card\", \"request\": \"Add a loyalty card\", \"knows\": [\"Prices are in euros\"]}}\n```";

/// Asks for a session in one that is in a group: the first one, and the one prepared.
fn prepared(place: &Place) -> (String, Value) {
    let id = place.conversation("~/project");
    let key = place.get("/api/conversations").body["projects"][0]["key"].clone();
    place.post("/api/groups", &json!({ "project": key, "name": "UI" }));
    place.act(&id, "settings", &json!({ "group": "UI" }));
    place.says(SESSION);
    place.talk(&id, "open another session for a loyalty card");
    let made = beside(place, &id);
    (id, made)
}

/// The session prepared from this one, once it is there.
fn beside(place: &Place, id: &str) -> Value {
    let c = place.until(id, |c| c["beside"]["group"].is_string());
    place.show(c["beside"]["id"].as_str().unwrap())
}

#[test]
fn a_session_is_prepared_in_the_same_group_and_waits() {
    let place = Place::new();
    let (first, made) = prepared(&place);
    assert_eq!(
        (&made["title"], &made["group"], &made["source"]),
        (
            &json!("Loyalty card"),
            &json!("UI"),
            &place.show(&first)["source"]
        )
    );
    assert_eq!(made["above"], json!(first), "under the one it comes from");
    assert_eq!(made["standing"]["sign"], "start");
    assert_eq!(made["prepared"]["request"], "Add a loyalty card");
    assert_eq!(made["prepared"]["from"], json!(first));
    let c = place.until(&first, |c| c["messages"].as_array().unwrap().len() == 3);
    assert_eq!(
        log(&c)[1..],
        ["It is ready.", "Prepared a session: Loyalty card"]
    );
    assert_eq!(place.prompts().len(), 1, "nothing starts by itself");
}

#[test]
fn it_goes_beside_when_the_user_says_so() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.says(SESSION.replace("\"knows\"", "\"beside\": true, \"knows\""));
    place.talk(&id, "open a session beside this one for a loyalty card");
    assert_eq!(beside(&place, &id)["above"], "");
}

#[test]
fn it_starts_with_what_the_user_made_of_it() {
    let place = Place::new();
    let (first, made) = prepared(&place);
    let id = made["id"].as_str().unwrap();
    let edit = json!({ "request": "Add a card, no points", "knows": ["Euros", " "] });
    let c = place.act(id, "prepared", &edit);
    assert_eq!(c["prepared"]["knows"], json!(["Euros"]));
    let empty = json!({ "request": " ", "knows": [] });
    place.act(id, "prepared", &empty);
    let refused = place.post(&format!("/api/conversations/{id}/start"), &json!({}));
    assert_eq!(refused.status, 409);
    place.act(id, "prepared", &edit);

    place.says("On it.");
    place.act(id, "start", &json!({}));
    let c = place.rest(id);
    assert!(log(&c)[0].starts_with("Add a card, no points\n") && log(&c)[0].ends_with("- Euros"));
    assert_eq!(
        (&c["prepared"], &c["title"]),
        (&json!(null), &json!("Add a card, no points"))
    );
    assert!(place.prompts()[1].contains("Add a card, no points"));
    assert_eq!(place.show(&first)["beside"], json!(null));
    let late = place.post(&format!("/api/conversations/{id}/prepared"), &edit);
    assert_eq!(late.status, 409);
}

#[test]
fn one_that_is_not_wanted_goes_away_for_good() {
    let place = Place::new();
    let (first, made) = prepared(&place);
    let id = made["id"].as_str().unwrap();
    place.act(id, "remove", &json!({}));
    assert_eq!(place.get(&format!("/api/conversations/{id}")).status, 404);
    assert!(!place.copy(id, "").exists());
    assert_eq!(place.show(&first)["beside"], json!(null));
    let place = place.restart();
    assert_eq!(place.get(&format!("/api/conversations/{id}")).status, 404);
}

#[test]
fn it_stays_when_the_one_that_prepared_it_is_deleted() {
    let place = Place::new();
    let (first, made) = prepared(&place);
    let id = made["id"].as_str().unwrap();
    place.post(&format!("/api/conversations/{first}/remove"), &json!({}));
    let left = &place.show(id)["prepared"];
    assert_eq!(
        (&left["from"], left["from_title"] == ""),
        (&json!(""), false)
    );
}

#[test]
fn a_folder_that_is_gone_is_said_and_the_answer_stays() {
    let place = Place::new();
    let id = place.conversation("~/project");
    std::fs::rename(place.project(), place.project().with_extension("gone")).unwrap();
    place.says(SESSION);
    place.talk(&id, "open another session for a loyalty card");
    let c = place.until(&id, |c| c["messages"].as_array().unwrap().len() == 3);
    assert_eq!(log(&c)[1], "It is ready.");
    assert!(log(&c)[2].starts_with("Could not prepare the session: "));
    assert_eq!(
        place.get("/api/conversations").body["projects"][0]["holds"]["all"],
        1
    );
}

#[test]
fn a_folder_that_became_too_big_is_not_copied() {
    let place = Place::new();
    let id = place.conversation("~/project");
    for number in 0..12 {
        let part = std::fs::File::create(place.project().join(format!("{number}.bin"))).unwrap();
        part.set_len(99_000_000).unwrap();
    }
    place.says(SESSION);
    place.talk(&id, "open another session for a loyalty card");
    let c = place.until(&id, |c| c["messages"].as_array().unwrap().len() == 3);
    assert!(log(&c)[2].contains("too big to copy"));
}

#[test]
fn a_note_to_a_work_can_ask_for_one_but_a_work_never_does_alone() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let with_session = || {
        let session = r#", "session": {"request": "Add a loyalty card"}}"#;
        done("changed").replace('}', session)
    };
    let tasks = json!([{ "title": "one", "proof": "p" }, { "title": "two", "proof": "p" }]);
    place.says(plan("true", &tasks));
    place.hand_over(&id);
    place.until(&id, |c| c["phase"] == "ready");
    place.says(with_session());
    place.act(&id, "start", &json!({}));
    let c = place.rest(&id);
    assert_eq!(c["beside"], json!(null), "nobody asked");

    place.says(with_session());
    place.act(
        &id,
        "messages",
        &json!({ "text": "and open a session for a card" }),
    );
    assert_eq!(beside(&place, &id)["title"], "Add a loyalty card");
}
