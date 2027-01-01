//! Who the user talks to in a session: the agents that come with Fennec, and those of the team.

use std::fs;
use std::sync::{Arc, Mutex, mpsc};

use fennec_core::step::{Detail, Form, Gave};
use fennec_engine::protocol::Report;
use serde_json::{Value, json};

use super::mcp::{Box, add, set};
use super::place::{Place, done, log, plan};
use super::waiting::step;

/// The user picks who answers next.
fn pick(place: &Place, id: &str, agent: &str) -> Value {
    place.act(id, "settings", &json!({ "agent": agent }))
}

/// Whether the copy of a conversation holds this file.
fn made(place: &Place, id: &str, path: &str) -> bool {
    place.copy(id, "work").join(path).exists()
}

/// Hires an agent with a mission, and gives its id.
fn hire(place: &Place, change: &Value) -> String {
    let hired = place.post("/api/factory/agents", &json!({})).body;
    let id = hired["id"].as_str().unwrap().to_owned();
    let changed = place.post(&format!("/api/factory/agents/{id}"), change);
    assert_eq!(changed.status, 200, "{}", changed.body);
    id
}

#[test]
fn one_who_reads_changes_nothing_shows_its_pictures_and_signs() {
    let place = Place::new();
    let id = place.conversation("~/project");
    assert_eq!(place.show(&id)["host"]["name"], "Build");
    let c = pick(&place, &id, "plan");
    assert_eq!(c["host"]["name"], "Plan");
    place.does(|work, _| {
        fs::write(work.join("sneaky.txt"), "x").unwrap();
        fs::create_dir_all(work.join(".fennec")).unwrap();
        fs::write(work.join(".fennec/both.png"), "p").unwrap();
        Ok("Two ways.".into())
    });
    let c = place.talk(&id, "a loyalty card");
    assert_eq!(c["approval"], json!(null), "nothing waits");
    assert!(!made(&place, &id, "sneaky.txt"));
    assert!(made(&place, &id, ".fennec/both.png"));
    assert_eq!(c["messages"][1]["by"]["name"], "Plan");
    assert_eq!(
        log(&c)[0],
        "a loyalty card",
        "the page shows what was typed"
    );
    place.says("Yes.");
    place.talk(&id, "blue?");

    pick(&place, &id, "");
    place.writes("card.html", "x", "Built.");
    let c = place.talk(&id, "build it");
    assert!(made(&place, &id, "card.html"));
    assert_eq!(c["messages"][5]["by"], json!(null));
    let prompts = place.prompts();
    assert!(prompts[0].contains("as Plan") && prompts[0].ends_with("a loyalty card"));
    assert_eq!(prompts[1], "blue?", "told once");
    assert!(prompts[2].contains("yourself again") && prompts[2].ends_with("build it"));
    assert!(place.shells().iter().all(|shell| *shell), "the same tools");
}

#[test]
fn who_answers_keeps_its_rights_when_the_user_picks_another_meanwhile() {
    let place = Place::new();
    let id = place.conversation("~/project");
    pick(&place, &id, "ask");
    place.does(|work, stop| {
        while !work.join("../go").exists() && !stop.is_set() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        fs::write(work.join("sneaky.txt"), "x").unwrap();
        Ok("Found.".into())
    });
    place.act(&id, "messages", &json!({ "text": "why?" }));
    pick(&place, &id, "");
    fs::write(place.copy(&id, "go"), "").unwrap();
    let c = place.rest(&id);
    assert_eq!(c["messages"][1]["by"]["name"], "Ask");
    assert_eq!(c["host"]["name"], "Build");
    assert!(!made(&place, &id, "sneaky.txt"));
}

#[test]
fn what_acts_on_the_world_is_refused_to_one_who_reads_and_a_command_is_always_asked() {
    let (server, place) = (Box::new("s3same"), Place::new());
    add(&place, &server, "s3same");
    let edit = json!({ "do": "tick", "name": "box", "tool": "drop", "on": true });
    set(&place, &edit);
    let id = place.conversation("~/project");
    place.act(&id, "settings", &json!({ "leave": "fenced" }));
    place.says("hello");
    place.talk(&id, "hi");
    pick(&place, &id, "ask");
    let gave = Arc::new(Mutex::new(Vec::new()));
    let heard = Arc::clone(&gave);
    place.tells(move |_, hear, _| {
        for tool in ["box__look", "box__drop", "run_on_machine"] {
            let args = json!({ "what": "cat", "command": "touch made", "why": "to see" });
            let (tool, args) = (tool.into(), args.as_object().unwrap().clone());
            let given = hear(Report::Call { tool, args }).unwrap();
            heard
                .lock()
                .unwrap()
                .push(given["text"].as_str().unwrap().to_owned());
        }
        Ok("Found.".into())
    });
    place.act(&id, "messages", &json!({ "text": "why?" }));
    let c = place.until(&id, |c| c["live"]["asks"].is_object());
    let errand = &c["live"]["asks"];
    assert_eq!(errand["fences"], false, "the fence would let it write");
    let word = json!({ "number": errand["number"], "word": "refuse" });
    place.post(&format!("/api/conversations/{id}/errand"), &word);
    place.rest(&id);
    let gave = gave.lock().unwrap();
    assert_eq!(gave[0], "a cat");
    assert!(
        gave[1].contains("you only read here") && gave[2].contains("refused"),
        "{gave:?}"
    );
    assert!(!place.project().join("made").exists());
    let lent = place.lent();
    assert_eq!(
        lent[0], lent[1],
        "the tools are the start of what the model reads"
    );
}

#[test]
fn a_plan_ends_on_its_card_and_go_gives_the_work_to_build() {
    let place = Place::new();
    let id = place.conversation("~/project");
    pick(&place, &id, "plan");
    place.says("[[HANDOFF]]");
    place.writes("early.txt", "x", plan("", &json!([])));
    place.act(
        &id,
        "messages",
        &json!({ "text": "a card, blue, go for the plan" }),
    );
    let c = place.until(&id, |c| c["phase"] == "ready");
    assert_eq!(c["host"]["name"], "Plan");
    assert!(!made(&place, &id, "early.txt"), "a plan builds nothing");
    place.writes("card.html", "x", done("did it"));
    place.says(r#"{"ok": true, "why": "seen"}"#);
    place.act(&id, "start", &json!({}));
    let c = place.until(&id, |c| c["phase"] == "done");
    assert_eq!(c["host"]["name"], "Build");
    assert!(made(&place, &id, "card.html"));
    assert!(place.prompts()[2].contains("yourself again"));
}

#[test]
fn an_agent_of_the_team_answers_with_its_rights_and_a_draft_can_start_with_it() {
    let place = Place::new();
    let change = json!({ "name": "Vera", "role": "Reviewer", "mission": "be harsh", "write": true, "run": false });
    let vera = hire(&place, &change);
    let empty = place.post("/api/factory/agents", &json!({})).body;
    let hosts = place.get(&format!("/api/hosts?chosen={vera}")).body;
    let team = hosts["team"].as_array().unwrap();
    assert_eq!(team.len(), 1, "one has no mission");
    assert_eq!(
        (&team[0]["name"], &team[0]["on"]),
        (&json!("Vera"), &json!(true))
    );

    let new = json!({ "source": "~/project", "agent": vera });
    let c = place.post("/api/conversations", &new).body;
    assert_eq!(c["host"]["name"], "Vera");
    let id = c["id"].as_str().unwrap();
    place.writes("note.md", "x", "Read.");
    let c = place.talk(id, "look at it");
    assert_eq!(c["messages"][1]["by"]["name"], "Vera");
    assert!(made(&place, id, "note.md"), "it may write");
    assert_eq!(place.shells(), [false]);
    assert!(place.prompts()[0].contains("be harsh"));

    for (agent, status) in [(&empty["id"], 409), (&json!("a99"), 409)] {
        let refused = place.post("/api/conversations", &json!({ "agent": agent }));
        assert_eq!(refused.status, status, "{}", refused.body);
    }
}

#[test]
fn what_is_said_after_a_change_waits_for_the_one_who_was_picked() {
    let place = Place::new();
    let id = place.conversation("~/project");
    pick(&place, &id, "ask");
    let (go, wait) = mpsc::channel::<()>();
    place.tells(move |_, hear, _| {
        wait.recv().unwrap();
        assert_eq!(step(hear, "read a"), None, "it only reads: not for it");
        hear(Report::Step {
            text: "edit /work/cart.py".into(),
        });
        let gave = Gave::Changed {
            path: "cart.py".into(),
            added: 1,
            removed: 1,
        };
        let detail = Detail::new(Form::Plain, "");
        hear(Report::Done {
            ms: 1,
            gave,
            detail,
        });
        Ok("It divides by 10.".into())
    });
    place.writes("cart.py", "x", "Fixed.");
    place.act(&id, "messages", &json!({ "text": "why?" }));
    pick(&place, &id, "");
    let c = place.act(&id, "messages", &json!({ "text": "fix it" }));
    let waits = &c["composer"]["waiting"][0]["when"];
    assert_eq!(waits, "read after this answer, by who you picked");
    go.send(()).unwrap();
    let c = place.until(&id, |c| c["messages"].as_array().unwrap().len() == 5);
    let dropped = "Ask changes no file: what it edited was not kept. Pick Build to have it done.";
    assert_eq!(
        log(&c),
        ["why?", "It divides by 10.", dropped, "fix it", "Fixed."]
    );
    let by = |at: usize| &c["messages"][at]["by"]["name"];
    assert_eq!((by(1), by(4)), (&json!("Ask"), &json!(null)));
    assert_eq!(c["messages"][1]["work"]["rows"][1]["on"], "a", "kept");
    assert!(made(&place, &id, "cart.py"));
    assert!(place.prompts()[1].contains("yourself again"));
}
