//! What the user sets for all of Fennec, and what it changes for the agent.

use std::fs;

use serde_json::{Value, json};

use super::models::Swap;
use super::place::Place;

pub const MODELS: &str = "/api/settings/models";
const SKILLS: &str = "/api/settings/skills";

/// Makes a change that is accepted, and gives the settings it leaves.
pub fn set(place: &Place, path: &str, edit: &Value) -> Value {
    let answer = place.post(path, edit);
    assert_eq!(answer.status, 200, "{}", answer.body);
    answer.body
}

/// The values of a menu.
pub fn all(picks: &Value) -> Vec<&str> {
    let picks = picks.as_array().unwrap().iter();
    picks.map(|pick| pick["value"].as_str().unwrap()).collect()
}

/// The change that adds a server that asks for nothing.
fn add(at: &str) -> Value {
    json!({ "do": "add", "name": "", "at": at, "way": { "by": "nothing" } })
}

/// Writes a skill.
fn skill(root: &std::path::Path, name: &str) {
    let folder = root.join(".claude/skills").join(name);
    fs::create_dir_all(&folder).unwrap();
    let text = format!("---\ndescription: Does {name}.\n---\nSteps of {name}.");
    fs::write(folder.join("SKILL.md"), text).unwrap();
}

#[test]
fn a_hidden_model_leaves_the_menus_but_not_the_session_that_has_it() {
    let server = Swap::new("qwen");
    let place = Place::with_models(&server.url);
    let kept = place.conversation("");
    place.act(&kept, "settings", &json!({ "model": "qwen" }));
    let hide = json!({ "do": "offer", "url": server.url, "id": "qwen", "on": false });
    let view = set(&place, MODELS, &hide);
    let lines = view["servers"][0]["models"].as_array().unwrap();
    let qwen = lines.iter().find(|line| line["id"] == "qwen").unwrap();
    assert_eq!(qwen["offered"], false);
    assert_eq!(
        all(&place.show(&kept)["brain"]["models"]),
        ["glimmer", "qwen"]
    );
    let status = place.get(&format!("/api/status?session={kept}")).body;
    assert_eq!(
        status["model"], "qwen",
        "the memory shown is the one of its own model"
    );
    let fresh = place.act(&kept, "settings", &json!({ "model": "glimmer" }));
    assert_eq!(all(&fresh["brain"]["models"]), ["glimmer"]);
    let last = place.post(
        MODELS,
        &json!({ "do": "offer", "url": server.url, "id": "glimmer", "on": false }),
    );
    assert_eq!(
        (last.status, &last.body["error"]),
        (409, &json!("One model must stay offered"))
    );
}

#[test]
fn a_server_is_added_and_says_how_it_is() {
    let (server, other) = (Swap::new("qwen"), Swap::new("glimmer"));
    let place = Place::with_models(&server.url);
    let view = set(&place, MODELS, &add("http://127.0.0.1:9"));
    let standing = |view: &Value| -> Vec<Value> {
        let lines = view["servers"].as_array().unwrap().iter();
        lines.map(|line| line["standing"].clone()).collect()
    };
    assert_eq!(standing(&view), ["2 models", "Does not answer"]);
    set(
        &place,
        MODELS,
        &json!({ "do": "remove", "url": "http://127.0.0.1:9/v1" }),
    );
    let view = set(&place, MODELS, &add(&other.url));
    assert_eq!(standing(&view), ["2 models", "2 models"]);
    let menu = &place.get("/api/mind").body["models"];
    assert_eq!(all(menu), ["glimmer", "qwen"], "a name is given once");
    let place = place.restart();
    assert_eq!(standing(&place.get(MODELS).body).len(), 2, "it is kept");
}

#[test]
fn new_sessions_follow_the_last_choice_unless_it_is_kept_apart() {
    let server = Swap::new("qwen");
    let place = Place::with_models(&server.url);
    let id = place.conversation("");
    let start = || {
        let view = place.get(MODELS).body;
        let models = view["start"]["models"].as_array().unwrap().clone();
        let on = models.into_iter().find(|pick| pick["on"] == true);
        on.unwrap()["value"].clone()
    };
    place.act(&id, "settings", &json!({ "model": "glimmer" }));
    assert_eq!(start(), "glimmer");
    set(&place, MODELS, &json!({ "do": "apart", "apart": true }));
    place.act(&id, "settings", &json!({ "model": "qwen" }));
    assert_eq!(start(), "glimmer");
}

#[test]
fn a_skill_that_is_off_is_no_longer_told_and_can_still_be_called() {
    let place = Place::new();
    let home = place.project().parent().unwrap().to_path_buf();
    skill(&home, "adr");
    skill(&place.project(), "ship");
    let id = place.conversation("~/project");
    let groups = place.get(SKILLS).body;
    assert_eq!(groups[0]["label"], "All your projects");
    assert_eq!(groups[1]["label"], "~/project");
    let groups = set(&place, SKILLS, &json!({ "name": "adr", "on": false }));
    assert_eq!(groups[0]["skills"][0]["on"], false);
    assert_eq!(groups[1]["skills"][0]["on"], true);
    place.says("done");
    place.talk(&id, "/adr the database");
    assert!(
        place
            .prompts()
            .last()
            .unwrap()
            .contains("/opt/skills/adr/SKILL.md")
    );
    let told = place.skills();
    assert_eq!(
        told,
        [[("ship".to_owned(), true), ("adr".to_owned(), false)]]
    );
}

#[test]
fn a_skill_is_read_where_it_is_and_nothing_else_is() {
    let place = Place::new();
    skill(&place.project(), "ship");
    let read = |project: &str, name: &str| {
        place.get(&format!(
            "/api/settings/skill?project={project}&name={name}"
        ))
    };
    let text = read("~/project", "ship").body["text"].take();
    assert_eq!(text, "Steps of ship.");
    assert_eq!(read("", "ship").status, 404);
    assert_eq!(read("~/project", "../../secret").status, 404);
    assert_eq!(read("/etc", "ship").status, 400);
}
