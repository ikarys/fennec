//! A team lent to a session, from the first message to the files in the folder.

use std::fs;

use fennec_core::factory::graph::{Graph, ME, Node};
use fennec_core::factory::team::Workflow;
use serde_json::{Value, json};

use crate::tests::factory::hire;
use crate::tests::place::{Place, done, log, plan};

/// Who looks at the whole agrees: no step of these workflows does it.
const OK: &str = r#"{"ok": true, "why": "fine"}"#;

/// Sam writes each chapter, Vera reads it, then the user looks at the reference first when `mine`.
fn story(place: &Place, mine: bool) {
    let ids = hire(place);
    let each = |id: &str, who: &str, does: &str| Node {
        each: true,
        ..Node::step(id, who, does)
    };
    let mut steps = vec![
        (each("write", &ids[2], "Writes the chapter"), ""),
        (each("read", &ids[3], "Reads it"), "write"),
    ];
    if mine {
        steps.insert(0, (Node::step("bible", &ids[2], "Writes the bible"), ""));
        steps.insert(
            1,
            (Node::step("yes", ME, "You agree on the bible"), "bible"),
        );
    }
    place.team(|team| {
        team.flows.push(Workflow {
            id: "w9".into(),
            name: "Long text".into(),
            part: "chapter".into(),
            settle: "the tone".into(),
            graph: Graph::line(&steps),
        });
    });
}

/// A plan with these chapters, none of which needs another.
fn chapters(ids: &[&str]) -> String {
    let tasks = ids.iter().map(
        |id| json!({ "id": id, "title": format!("Chapter {id}"), "proof": format!("all of {id}") }),
    );
    let mut plan: Value = serde_json::from_str(&plan("", &tasks.collect())).unwrap();
    plan["brief"] = json!("Maud is a keeper.");
    plan.to_string()
}

/// The first message goes with the workflow, and its plan waits.
fn planned(place: &Place, source: &str, ids: &[&str]) -> String {
    let id = place.conversation(source);
    place.says(chapters(ids));
    let leaves = json!({ "text": "a story of the sea", "flow": "w9" });
    place.act(&id, "handoff", &leaves);
    place.until(&id, |c| c["phase"] == "ready");
    id
}

fn refused(why: &str) -> String {
    json!({ "status": "refused", "summary": why }).to_string()
}

fn blocked(question: &str) -> String {
    json!({ "status": "blocked", "summary": "stuck", "question": question }).to_string()
}

/// A chapter is written, in its own file.
fn wrote(id: &str) -> String {
    let (summary, shows) = (format!("wrote {id}"), format!("{id}.md"));
    json!({ "status": "done", "summary": summary, "shows": shows }).to_string()
}

/// A story in two chapters, done, whose result waits for the user.
fn told(place: &Place) -> String {
    story(place, false);
    let id = planned(place, "~/project", &["a", "b"]);
    place.writes("a.md", "a", wrote("a"));
    place.says(done("a holds"));
    place.writes("b.md", "b", wrote("b"));
    place.says(done("b holds"));
    place.says(OK);
    place.act(&id, "start", &json!({}));
    let c = place.rest(&id);
    assert_eq!(c["phase"], "done");
    let board = &c["sheet"]["board"];
    assert_eq!(board["heading"], "2 chapters, for you to decide");
    let shown = |at: usize| board["pieces"][at]["shows"]["path"].as_str();
    assert_eq!((shown(0), shown(1)), (Some("a.md"), Some("b.md")));
    id
}

#[test]
fn a_first_message_goes_to_a_team_and_the_session_goes_on_after_it() {
    let place = Place::new();
    story(&place, false);
    let id = planned(&place, "~/project", &["a", "b", "d"]);
    let asked = &place.prompts()[0];
    for told in [
        "The user just said: a story of the sea",
        "Long text",
        "up to 40",
        "the tone",
    ] {
        assert!(asked.contains(told), "{told}: {asked}");
    }
    // A correction keeps the workflow.
    place.says("[[HANDOFF]]");
    place.says(chapters(&["a", "b"]));
    place.act(&id, "messages", &json!({ "text": "two chapters" }));
    let corrected = |c: &Value| {
        c["phase"] == "ready"
            && c["sheet"]["frame"]["tasks"]
                .as_array()
                .is_some_and(|tasks| tasks.len() == 2)
    };
    place.until(&id, corrected);
    assert!(place.prompts()[2].contains("Long text"));

    place.writes("a.md", "a", done("wrote a"));
    place.says(refused("too short"));
    place.writes("a.md", "a longer", done("wrote more"));
    place.says(done("a holds"));
    place.writes("b.md", "b", done("wrote b"));
    place.says(done("b holds"));
    place.says(OK);
    place.act(&id, "settings", &json!({ "filing": "session" }));
    place.act(&id, "start", &json!({}));
    let c = place.rest(&id);
    assert_eq!(c["phase"], "done", "{c:#}");
    let prompts = place.prompts();
    assert_eq!(prompts.len(), 11, "nobody reads a chapter twice");
    assert!(prompts[3].contains("Maud is a keeper.") && prompts[3].contains("Chapter a"));
    assert!(prompts[5].contains("too short"));
    // Nothing goes in the folder before the user looked, whatever they chose for the files.
    assert!(!place.project().join("a.md").exists());
    // It is a session, and none of the works of the factory.
    let tree = place.get("/api/conversations").body;
    assert_eq!(tree["projects"][0]["sessions"][0]["id"], id.as_str());
    assert!(place.works().is_empty());

    let engine = place.sessions();
    place.says("Yes, in two.");
    place.talk(&id, "is it in two?");
    let prompts = place.prompts();
    let last = prompts.last().unwrap();
    assert!(
        last.contains("wrote more") && last.contains("follows.)\nis it in two?\n\n(From the tool"),
        "{last}"
    );
    assert_eq!(
        place.lent().last().unwrap(),
        &["run_on_machine"],
        "the rights of a session"
    );
    assert_eq!(place.sessions().len(), engine.len() + 1);
    place.says("Sure.");
    place.talk(&id, "thanks");
    let prompts = place.prompts();
    let last = prompts.last().unwrap();
    assert!(last.starts_with("thanks\n\n"), "it is told once: {last}");

    place.act(&id, "verdict", &json!({ "good": true }));
    assert_eq!(
        fs::read_to_string(place.project().join("a.md")).unwrap(),
        "a longer"
    );
}

#[test]
fn what_is_sent_back_is_done_again_and_nothing_else() {
    let place = Place::new();
    let id = told(&place);
    let before = place.prompts().len();
    // Names nobody knows are not a choice.
    let hostile =
        json!({ "redo": [{ "part": "../a" }, { "part": "write.a" }, {}, { "part": "z" }] });
    let path = format!("/api/conversations/{id}/verdict");
    assert_eq!(place.post(&path, &hostile).status, 409);
    assert_eq!(place.post(&path, &json!({})).status, 409);
    place.writes("b.md", "b again", done("wrote b again"));
    place.says(done("b holds now"));
    place.says(OK);
    let again = json!({ "redo": [{ "part": "b", "why": "make it sad" }, { "part": "z" }] });
    place.act(&id, "verdict", &again);
    let c = place.rest(&id);
    assert_eq!(c["phase"], "done");
    let prompts = place.prompts();
    assert_eq!(prompts.len(), before + 4);
    assert!(prompts[before].contains("make it sad") && prompts[before].contains("Chapter b"));
    assert!(log(&c).contains(&"Chapter b: make it sad"));
    assert_eq!(
        fs::read_to_string(place.copy(&id, "work").join("a.md")).unwrap(),
        "a"
    );
}

#[test]
fn a_chapter_that_is_stuck_lets_the_others_go_on_and_a_restart_loses_nothing() {
    let place = Place::new();
    story(&place, false);
    let id = planned(&place, "~/project", &["a", "b"]);
    place.says(blocked("Does Maud live?"));
    place.writes("b.md", "b", done("wrote b"));
    place.says(done("b holds"));
    place.act(&id, "start", &json!({}));
    let c = place.rest(&id);
    assert_eq!(c["phase"], "blocked");
    assert!(place.copy(&id, "work").join("b.md").exists());
    let place = place.restart();
    place.writes("a.md", "a", done("wrote a"));
    place.says(done("a holds"));
    place.says(OK);
    place.act(&id, "messages", &json!({ "text": "She lives" }));
    assert_eq!(place.rest(&id)["phase"], "done");
    assert!(place.prompts()[0].contains("She lives"));
}

#[test]
fn a_proof_that_is_wrong_is_put_right_once_the_user_says_so() {
    let place = Place::new();
    story(&place, false);
    let id = place.conversation("~/project");
    let part = json!([{ "id": "a", "title": "Chapter a", "proof": "it has 40 lines", "check": "test 50 = 40" }]);
    place.says(plan("test 50 = 40", &part));
    let leaves = json!({ "text": "a story of the sea", "flow": "w9" });
    place.act(&id, "handoff", &leaves);
    place.until(&id, |c| c["phase"] == "ready");
    let answer = |status: &str| {
        let correction = json!({ "wrong": "40", "right": "50" });
        json!({ "status": status, "summary": "wrote a", "question": "40 or 50?", "correction": correction }).to_string()
    };
    // Nobody but the user changes a proof.
    place.says(answer("blocked"));
    place.act(&id, "start", &json!({}));
    let c = place.rest(&id);
    assert_eq!(c["phase"], "blocked");
    let told = "As you said, the proof now has \"50\" in place of \"40\".";
    assert!(!log(&c).contains(&told));
    place.says(answer("done"));
    place.says(done("a holds"));
    place.act(&id, "messages", &json!({ "text": "50" }));
    let c = place.rest(&id);
    assert_eq!(c["phase"], "done", "{c}");
    assert!(log(&c).contains(&told), "{:?}", log(&c));
}

#[test]
fn the_user_is_called_at_their_step_and_a_stop_is_taken_up_again() {
    let place = Place::new();
    story(&place, true);
    let id = planned(&place, "", &["a"]);
    place.writes("bible.md", "Maud", done("the bible"));
    place.act(&id, "start", &json!({}));
    let c = place.rest(&id);
    assert_eq!((&c["phase"], place.prompts().len()), (&json!("blocked"), 2));
    let (go, wait) = std::sync::mpsc::channel::<()>();
    place.does(move |_, stop| {
        go.send(()).unwrap();
        while !stop.is_set() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Err("stopped".into())
    });
    place.act(&id, "messages", &json!({ "text": "Approve" }));
    wait.recv().unwrap();
    place.act(&id, "stop", &json!({}));
    let c = place.rest(&id);
    assert_eq!(c["phase"], "chat");
    // They talk with their own agent, and the team waits.
    place.says("The bible is done, not the chapter.");
    place.talk(&id, "where is it?");
    assert!(
        place
            .prompts()
            .last()
            .unwrap()
            .contains("stopped it before its end")
    );
    place.writes("a.md", "a", done("wrote a"));
    place.says(done("a holds"));
    place.says(OK);
    place.act(&id, "start", &json!({}));
    assert_eq!(place.rest(&id)["phase"], "done");
}

#[test]
fn a_workflow_that_is_gone_or_empty_starts_nothing() {
    let place = Place::new();
    story(&place, false);
    let id = place.conversation("");
    let path = format!("/api/conversations/{id}/handoff");
    let unknown = json!({ "text": "a story", "flow": "nope" });
    assert!(place.post(&path, &unknown).status >= 400);
    place.team(|team| team.flows.last_mut().unwrap().graph = Graph::default());
    let empty = json!({ "text": "a story", "flow": "w9" });
    assert_eq!(place.post(&path, &empty).status, 409);
    assert_eq!(place.show(&id)["phase"], "chat");
    assert!(place.prompts().is_empty());
}

#[test]
fn the_menu_lists_the_workflows_and_adds_one_that_is_ready() {
    let place = Place::new();
    let launch = || place.get("/api/factory/launch").body;
    let ready = |id: &str| place.post("/api/factory/ready", &json!({ "id": id }));
    assert_eq!(launch()["flows"], json!([]));
    assert_eq!(launch()["ready"].as_array().unwrap().len(), 4);
    assert_eq!(ready("../long-text").status, 409);
    let added = ready("long-text");
    assert_eq!(added.status, 200);
    assert_eq!(ready("long-text").status, 409, "it is there");
    let flows = launch()["flows"].clone();
    assert_eq!(
        flows,
        json!([{ "id": added.body["id"], "name": "Long text", "about": "4 steps" }])
    );

    let id = place.conversation("");
    place.says(chapters(&["a", "b"]));
    let leaves = json!({ "text": "a story", "flow": added.body["id"] });
    place.act(&id, "handoff", &leaves);
    let c = place.until(&id, |c| c["phase"] == "ready");
    let crew = &c["crew"];
    assert_eq!(
        (&crew["flow"], &crew["parts"]),
        (&json!("Long text"), &json!("2 chapters, each on its own"))
    );
    assert_eq!(crew["legs"][1]["times"], 2);
    // Removed meanwhile: the plan still shows, and does not start.
    place.team(|team| team.flows.clear());
    assert_eq!(place.show(&id)["crew"], Value::Null);
    let start = place.post(&format!("/api/conversations/{id}/start"), &json!({}));
    assert!(start.status >= 400);
}
