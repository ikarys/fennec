//! The model that answers and its effort: chosen by the user, loaded by its server.

use serde_json::{Value, json};

use super::models::Swap;
use super::place::{Place, done, log, plan};

/// What is chosen in a menu, "" for nothing.
fn on(picks: &Value) -> &str {
    let mut picks = picks.as_array().unwrap().iter();
    let chosen = picks.find(|pick| pick["on"] == true);
    chosen.map_or("", |pick| pick["value"].as_str().unwrap())
}

/// Everything in a menu.
fn all(picks: &Value) -> Vec<&str> {
    let picks = picks.as_array().unwrap().iter();
    picks.map(|pick| pick["value"].as_str().unwrap()).collect()
}

/// A model and an effort, as the engine was asked.
fn mind(model: &str, effort: &str) -> (String, String) {
    (model.into(), effort.into())
}

#[test]
fn a_session_changes_its_model_and_its_effort() {
    let server = Swap::new("qwen");
    let place = Place::with_models(&server.url);
    let id = place.conversation("");
    let brain = place.show(&id)["brain"].take();
    assert_eq!(
        (on(&brain["models"]), on(&brain["efforts"])),
        ("qwen", "high")
    );
    assert_eq!(all(&brain["efforts"]), ["off", "low", "high", "xhigh"]);
    // The effort alone loads nothing.
    place.act(&id, "settings", &json!({ "effort": "low" }));
    place.says("hello");
    place.talk(&id, "hi");
    assert!(server.loaded().is_empty(), "it was already");
    let c = place.act(&id, "settings", &json!({ "model": "glimmer" }));
    let note = c["brain"]["note"].as_str().unwrap();
    assert_eq!(note, "Glimmer is not loaded: it loads first.");
    assert!(server.loaded().is_empty(), "nothing before a message");
    server.slow(true);
    place.says("hello again");
    place.act(&id, "messages", &json!({ "text": "hi" }));
    let loading = |c: &Value| c["activity"]["plain"] == "Loading Glimmer";
    place.until(&id, loading);
    server.slow(false);
    place.rest(&id);
    assert_eq!(server.loaded(), ["glimmer"]);
    // Glimmer had never been seen: it told what it accepts once loaded.
    let brain = place.show(&id)["brain"].take();
    assert_eq!(all(&brain["efforts"]), ["low", "medium", "high", "xhigh"]);
    assert_eq!(brain["note"], "");
    assert_eq!(place.minds(), [mind("qwen", "low"), mind("glimmer", "")]);
}

#[test]
fn a_new_session_takes_the_last_choice() {
    let server = Swap::new("qwen");
    let place = Place::with_models(&server.url);
    let first = place.conversation("");
    place.act(&first, "settings", &json!({ "effort": "off" }));
    let second = place.conversation("");
    assert_eq!(on(&place.show(&second)["brain"]["efforts"]), "off");
    // Chosen before the session exists.
    let brain = place.post("/api/mind", &json!({ "effort": "xhigh" })).body;
    assert_eq!(on(&brain["efforts"]), "xhigh");
    assert_eq!(place.get("/api/mind").body, brain);
    let third = place.conversation("");
    assert_eq!(on(&place.show(&third)["brain"]["efforts"]), "xhigh");
    assert_eq!(on(&place.show(&first)["brain"]["efforts"]), "off");
}

#[test]
fn what_a_model_does_not_accept_is_refused() {
    let server = Swap::new("qwen");
    let place = Place::with_models(&server.url);
    let id = place.conversation("");
    for wrong in [json!({ "effort": "medium" }), json!({ "model": "flux" })] {
        for path in ["/api/mind", &format!("/api/conversations/{id}/settings")] {
            assert_eq!(place.post(path, &wrong).status, 409, "{wrong} {path}");
        }
    }
}

#[test]
fn a_model_that_cannot_be_loaded_ends_the_turn() {
    let server = Swap::new("qwen");
    let place = Place::with_models(&server.url);
    let id = place.conversation("");
    place.act(&id, "settings", &json!({ "model": "glimmer" }));
    server.breaks("not enough memory");
    let c = place.talk(&id, "hi");
    let last = log(&c).pop().unwrap().to_owned();
    assert_eq!(
        last,
        "Engine error: Glimmer could not be loaded: not enough memory"
    );
    assert!(place.minds().is_empty(), "no other model answers for it");
}

#[test]
fn a_model_that_loads_can_be_given_up() {
    let server = Swap::new("qwen");
    let place = Place::with_models(&server.url);
    let id = place.conversation("");
    place.act(&id, "settings", &json!({ "model": "glimmer" }));
    server.slow(true);
    place.act(&id, "messages", &json!({ "text": "hi" }));
    place.until(&id, |c| c["activity"]["plain"] == "Loading Glimmer");
    place.act(&id, "stop", &json!({}));
    assert_eq!(log(&place.rest(&id)).pop(), Some("Stopped."));
    assert!(place.minds().is_empty());
}

#[test]
fn a_chosen_model_that_leaves_is_waited_for() {
    let server = Swap::new("qwen");
    let place = Place::with_models(&server.url);
    let id = place.conversation("");
    place.act(&id, "settings", &json!({ "model": "glimmer" }));
    server.leaves();
    place.act(&id, "messages", &json!({ "text": "hi" }));
    let c = place.until(&id, |c| {
        let doing = c["activity"]["raw"].as_str();
        doing.is_some_and(|text| text.starts_with("Model unreachable"))
    });
    assert_eq!(on(&c["brain"]["models"]), "glimmer");
    assert!(place.minds().is_empty(), "no other model answers for it");
}

#[test]
fn when_nothing_is_loaded_the_first_model_is() {
    let server = Swap::new("");
    let place = Place::with_models(&server.url);
    let id = place.conversation("");
    place.says("hello");
    place.talk(&id, "hi");
    assert_eq!(server.loaded(), ["glimmer"], "never the one of pictures");
    assert_eq!(place.minds()[0].0, "glimmer");
}

#[test]
fn a_work_is_judged_by_the_model_that_did_it() {
    let server = Swap::new("glimmer");
    let place = Place::with_models(&server.url);
    let id = place.conversation("~/project");
    place.act(&id, "settings", &json!({ "effort": "medium" }));
    place.says(plan("", &json!([])));
    place.hand_over(&id);
    place.until(&id, |c| c["phase"] == "ready");
    place.writes("a.txt", "one\ntwo\n", done("changed"));
    place.says(r#"{"proved": true, "evidence": "seen"}"#);
    place.act(&id, "start", &json!({}));
    place.rest(&id);
    let minds = place.minds();
    assert!(minds.len() >= 3);
    assert!(minds.iter().all(|one| *one == mind("glimmer", "medium")));
}

#[test]
fn an_agent_works_with_its_own_model() {
    let server = Swap::new("qwen");
    let place = Place::with_models(&server.url);
    let factory = |path: &str, body: Value| place.post(&format!("/api/factory/{path}"), &body);
    assert_eq!(factory("start-up", json!({})).status, 200);
    let sam = place.team(|team| team.agents[2].id.clone());
    let path = format!("agents/{sam}");
    assert_eq!(factory(&path, json!({ "model": "gpt" })).status, 409);
    let changed = factory(&path, json!({ "model": "qwen", "effort": "xhigh" }));
    assert_eq!(changed.status, 200, "{changed:?}");
    let sheet = place.get(&format!("/api/factory?agent={sam}")).body;
    assert_eq!(on(&sheet["agent"]["brain"]["models"]), "qwen");
    assert_eq!(on(&sheet["agent"]["brain"]["efforts"]), "xhigh");
    // The choice of the user for their sessions is not the one of the agents.
    assert_eq!(on(&place.get("/api/mind").body["efforts"]), "high");
    place.says(done("changed"));
    let given = json!({ "to": sam, "project": "", "text": "say two" });
    let id = factory("tasks", given).body["work"]
        .as_str()
        .unwrap()
        .to_owned();
    let c = place.rest(&id);
    assert_eq!(c["brain"], Value::Null);
    assert_eq!(place.minds()[0], mind("qwen", "xhigh"));
    let refused = place.post(
        &format!("/api/conversations/{id}/settings"),
        &json!({ "effort": "low" }),
    );
    assert_eq!(refused.status, 409);
}
