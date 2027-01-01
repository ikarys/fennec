//! What the user keeps from one session to the next.

use std::fs;

use serde_json::{Value, json};

use super::place::{Place, log};
use super::settings::set;

const MEMORY: &str = "/api/settings/memory";

/// Has the agent propose facts, and gives the message that holds them.
fn proposed(place: &Place, id: &str, marks: &str) -> Value {
    place.says(format!("Done.\n\n{marks}"));
    let c = place.talk(id, "go on");
    c["messages"].as_array().unwrap().last().unwrap().clone()
}

/// What is on the sheets, by name.
fn sheets(place: &Place) -> Vec<(String, Vec<String>)> {
    let view = place.get(MEMORY).body;
    let text = |one: &Value, key: &str| one[key].as_str().unwrap().to_owned();
    let facts = |sheet: &Value| {
        let facts = sheet["facts"].as_array().unwrap().iter();
        facts.map(|fact| text(fact, "text")).collect()
    };
    let sheets = view["sheets"].as_array().unwrap().iter();
    sheets
        .map(|sheet| (text(sheet, "label"), facts(sheet)))
        .collect()
}

#[test]
fn nothing_is_kept_before_the_user_says_so_and_then_the_next_session_knows() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let said = proposed(
        &place,
        &id,
        "[[KEEP me: Short answers]]\n[[KEEP Images (made with Klein): No oil painting]]\n[[KEEP project: No new crate]]",
    );
    assert_eq!(said["text"], "Done.");
    assert_eq!(
        said["keeps"][2],
        json!({ "place": "project", "label": "this project", "text": "No new crate", "kept": false })
    );
    assert_eq!(sheets(&place), []);
    let at = &said["at"];
    let keep = |offer: &str, place_named: &str, text: &str| {
        let keep = json!({ "place": place_named, "text": text });
        place.act(
            &id,
            "keep",
            &json!({ "at": at, "offer": offer, "keep": keep }),
        )
    };
    keep("Short answers", "me", "Short answers, in French");
    keep("No new crate", "project", "No new crate");
    let c = keep("No oil painting", "images", "No oil painting");
    let keeps = &c["messages"][1]["keeps"];
    assert_eq!(
        (&keeps[0]["text"], &keeps[0]["kept"]),
        (&json!("Short answers, in French"), &json!(true))
    );
    let again = json!({ "at": at, "offer": "No new crate", "keep": null });
    let again = place.post(&format!("/api/conversations/{id}/keep"), &again);
    assert_eq!(again.status, 409);
    assert_eq!(
        sheets(&place),
        [
            ("you".into(), vec!["Short answers, in French".into()]),
            ("~/project".into(), vec!["No new crate".into()]),
            ("images".into(), vec!["No oil painting".into()]),
        ]
    );

    // The session goes on with what it was told at its start: its model server has it already.
    place.says("ok");
    place.talk(&id, "and?");
    let memories = place.memories();
    let told = |at: usize| memories[at].as_ref().unwrap().0.clone();
    assert_eq!(told(0), told(1));
    assert!(!told(0).contains("Short answers"));
    assert!(memories[1].as_ref().unwrap().1[0].contains("- No oil painting"));

    let place = place.restart();
    let next = place.conversation("~/project");
    place.says("[[KEEP me: Short answers, in French]]");
    let c = place.talk(&next, "hi");
    assert_eq!(c["messages"][1]["keeps"], json!([]), "it is known");
    let (told, _) = place.memories()[0].clone().unwrap();
    for part in [
        "- Short answers, in French",
        "- No new crate",
        "- /opt/memory/images.md: made with Klein",
    ] {
        assert!(told.contains(part), "{part}");
    }
    assert!(!told.contains("No oil painting"));
}

#[test]
fn what_is_declined_leaves_no_trace() {
    let place = Place::new();
    let id = place.conversation("");
    let said = proposed(&place, &id, "[[KEEP me: x]]");
    let no = json!({ "at": said["at"], "offer": "x", "keep": null });
    let c = place.act(&id, "keep", &no);
    assert_eq!(c["messages"][1]["keeps"], json!([]));
    assert_eq!(sheets(&place), []);
}

#[test]
fn a_fact_with_no_folder_to_go_to_waits() {
    let place = Place::new();
    let id = place.conversation("");
    let said = proposed(&place, &id, "[[KEEP project: x]]");
    let keep =
        json!({ "at": said["at"], "offer": "x", "keep": { "place": "project", "text": "x" } });
    let refused = place.post(&format!("/api/conversations/{id}/keep"), &keep);
    assert_eq!(refused.status, 409);
    assert_eq!(place.show(&id)["messages"][1]["keeps"][0]["kept"], false);
}

#[test]
fn a_fact_is_typed_without_asking_the_model() {
    let place = Place::new();
    fs::create_dir(place.project().join(".git")).unwrap();
    fs::create_dir(place.project().join("web")).unwrap();
    let id = place.conversation("~/project/web");
    let say = |text: &str| place.act(&id, "messages", &json!({ "text": text }));
    let c = say("/remember Use tabs");
    assert_eq!(
        log(&c),
        ["Kept for your next sessions (~/project): Use tabs"]
    );
    say("/remember me: Short answers");
    assert_eq!(place.prompts(), [""; 0]);
    let empty = json!({ "text": "/remember" });
    let empty = place.post(&format!("/api/conversations/{id}/messages"), &empty);
    assert_eq!(empty.status, 409, "{empty:?}");
    assert_eq!(
        sheets(&place),
        [
            ("you".into(), vec!["Short answers".into()]),
            ("~/project".into(), vec!["Use tabs".into()]),
        ]
    );
}

#[test]
fn a_fact_cannot_start_a_session_and_the_page_says_where_it_goes() {
    let place = Place::new();
    let start = json!({ "source": "~/project", "text": "/remember Use tabs" });
    let refused = place.post("/api/conversations", &start);
    assert_eq!(refused.status, 400, "{refused:?}");
    let said = refused.body["error"].as_str().unwrap();
    assert!(said.contains("Settings > Memory"), "{said}");
    assert_eq!(sheets(&place), []);
}

#[test]
fn the_settings_change_what_is_kept() {
    let place = Place::new();
    let change = |edit: Value| set(&place, MEMORY, &edit);
    change(json!({ "do": "add", "place": "Jeu vidéo", "text": "No gore" }));
    change(json!({ "do": "add", "place": "~/project", "text": "Use tabs" }));
    change(json!({ "do": "describe", "name": "jeu-video", "about": "the game" }));
    let view = change(json!({ "do": "amend", "id": 0, "text": "No blood" }));
    assert_eq!(view["sheets"][1]["about"], "the game");
    change(json!({ "do": "move", "id": 0, "place": "~/project" }));
    assert_eq!(
        sheets(&place),
        [(
            "~/project".into(),
            vec!["Use tabs".into(), "No blood".into()]
        )]
    );
    change(json!({ "do": "forget", "id": 1 }));
    let name = place.project().display().to_string();
    change(json!({ "do": "forget_sheet", "name": name }));
    assert_eq!(sheets(&place), []);
    let gone = place.post(MEMORY, &json!({ "do": "forget", "id": 0 }));
    assert_eq!(gone.status, 409);
}

#[test]
fn earlier_sessions_are_read_by_a_new_one_which_only_proposes() {
    let place = Place::new();
    let told = |text: &str| {
        let id = place.conversation("~/project");
        place.says("Fine.");
        place.talk(&id, text);
        id
    };
    let ids = [told("Never a new crate"), told("Tabs, always")];
    place.says("Two things.\n[[KEEP project: No new crate]]\n[[KEEP project: Tabs]]");
    let learn = format!("{MEMORY}/learn");
    let started = place.post(&learn, &json!({ "ids": ids }));
    let c = place.rest(started.body["id"].as_str().unwrap());
    assert_eq!(c["project"]["label"], "project");
    let request = &c["messages"][0];
    assert_eq!(
        request["text"],
        "Find what to keep from “Never a new crate”, “Tabs, always”"
    );
    let read = place.prompts().pop().unwrap();
    assert!(read.contains("User: Never a new crate") && read.contains("User: Tabs, always"));
    assert_eq!(c["messages"][1]["keeps"].as_array().unwrap().len(), 2);
    assert_eq!(sheets(&place), []);

    let none: [&str; 0] = [];
    assert_eq!(place.post(&learn, &json!({ "ids": none })).status, 409);
    assert_eq!(place.post(&learn, &json!({ "ids": ["c_zz"] })).status, 404);
}
