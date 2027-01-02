//! What the user sets for all of Fennec, and what it changes for the agent.

use std::fs;

use fennec_core::mind::{Efforts, Known};
use fennec_core::view::models::Standing;
use serde_json::{Value, json};

use super::models::Swap;
use super::place::Place;
use crate::engine::agent::Agent;
use crate::engine::model::{Model, Runner};
use crate::models::listed::Served;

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

/// An agent with one model, `helper/big`.
pub fn helper(standing: Standing) -> Agent {
    let up = standing == Standing::Ready;
    let known = Known {
        id: "helper/big".into(),
        label: "Big".into(),
        efforts: Efforts::default(),
        up,
        hidden: !up,
        from: "Helper".into(),
        agent: true,
        away: true,
        locked: !up,
    };
    let model = Model {
        id: "big".into(),
        away: true,
        sees: Some(true),
        runner: Runner::Claude,
        ..Model::default()
    };
    Agent {
        id: "helper",
        name: "Helper",
        standing,
        models: vec![Served {
            known,
            model,
            talks: true,
            draws: false,
        }],
    }
}

#[test]
fn an_agent_has_its_own_line_and_is_picked_before_its_models() {
    let place = Place::new();
    place.has_agent(helper(Standing::Ready));
    let view = place.get(MODELS).body;
    assert_eq!(view["agents"][0]["login"], "out");
    assert_eq!(view["agents"][0]["models"][0]["id"], "helper/big");
    assert_eq!(view["servers"].as_array().unwrap().len(), 1);
    assert!(!all(&view["pictures"]).contains(&"helper/big"));
    let id = place.conversation("");
    let menu = || all_of(&place, &id);
    assert!(menu().contains(&"helper/big".into()));
    let offer = |on: bool| json!({ "do": "offer", "url": "helper", "id": "helper/big", "on": on });
    let view = set(&place, MODELS, &offer(false));
    assert_eq!(view["agents"][0]["models"][0]["offered"], false);
    assert!(!menu().contains(&"helper/big".into()));
    set(&place, MODELS, &offer(true));
    assert!(menu().contains(&"helper/big".into()));
    let models = || place.show(&id)["brain"]["models"].clone();
    assert!(!all(&models()).contains(&"helper/big"));
    place.act(&id, "settings", &json!({ "model": "helper/big" }));
    assert_eq!(all(&models()), ["helper/big"]);
    set(&place, MODELS, &json!({ "do": "look", "url": "helper" }));
    assert_eq!(place.looked(), ["helper"]);
}

#[test]
fn a_session_keeps_the_agent_it_chose_when_the_user_is_logged_out_of_it() {
    let place = Place::new();
    place.has_agent(helper(Standing::Ready));
    let (chosen, other) = (place.conversation(""), place.conversation(""));
    place.act(&chosen, "settings", &json!({ "model": "helper/big" }));
    place.has_agent(helper(Standing::LoggedOut));
    let view = place.get(MODELS).body;
    assert_eq!(view["agents"][0]["login"], "in");
    assert_eq!(view["agents"][0]["models"], json!([]));
    assert!(!all_of(&place, &other).contains(&"helper/big".into()));
    // No other model answers in its place, and it does not wait for what only the user can do.
    let c = place.talk(&chosen, "go");
    assert!(
        c.to_string().contains("Helper cannot work now: log in"),
        "{c:#}"
    );
    assert!(place.minds().iter().all(|(model, _)| model != "script"));
}

/// The models a session can choose.
fn all_of(place: &Place, id: &str) -> Vec<String> {
    let picks = &place.show(id)["brain"]["agents"];
    all(picks).into_iter().map(Into::into).collect()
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
    let view = place.get(SKILLS).body;
    assert_eq!(view["places"][0]["label"], "All your projects");
    assert_eq!(view["places"][1]["label"], "~/project");
    let off = json!({ "project": "", "names": ["adr", "no skill"], "on": false });
    let view = set(&place, SKILLS, &off);
    assert_eq!(view["group"]["skills"][0]["on"], false);
    let here = format!("{SKILLS}?project=~/project");
    let names = |view: &Value| -> Vec<(String, bool)> {
        let skills = view["group"]["skills"].as_array().unwrap().iter();
        let one = |one: &Value| (one["name"].as_str().unwrap().into(), one["on"] == true);
        skills.map(one).collect()
    };
    let both = [("ship".to_owned(), true), ("adr".to_owned(), false)];
    assert_eq!(names(&place.get(&here).body), both);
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
    assert_eq!(told, [both]);
    // One project wants it.
    let on = json!({ "project": "~/project", "names": ["adr"], "on": true });
    set(&place, SKILLS, &on);
    let all = place.get(SKILLS).body;
    assert_eq!(all["group"]["skills"][0]["except"], "on in ~/project");
    place.says("done");
    place.talk(&id, "again");
    assert!(place.skills().last().unwrap().iter().all(|(_, on)| *on));
    let away = json!({ "project": "/etc", "names": ["adr"], "on": true });
    assert_eq!(place.post(SKILLS, &away).status, 400);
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
