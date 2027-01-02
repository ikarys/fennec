//! Calling a command: what is offered, what the model gets, and keeping a new one.

use std::fs;
use std::sync::mpsc;

use serde_json::{Value, json};

use super::place::{Place, log};
use super::waiting::step;

/// Writes a command in the project of the user.
fn command(place: &Place, name: &str, text: &str) {
    let folder = place.project().join(".claude/commands");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(name).with_extension("md"), text).unwrap();
}

/// What is offered for a line, by name.
fn offered(menu: &Value) -> Vec<String> {
    let picks = menu["picks"].as_array().unwrap().iter();
    picks
        .map(|one| {
            ["before", "word", "after"]
                .map(|part| one[part].as_str().unwrap())
                .concat()
        })
        .collect()
}

#[test]
fn the_model_gets_the_prompt_and_the_log_keeps_the_words() {
    let place = Place::new();
    command(
        &place,
        "fix",
        "Find the cause of: $ARGUMENTS\n\nThen fix it.",
    );
    let id = place.conversation("~/project");
    place.says("Fixed.");
    let c = place.talk(&id, "/fix the total");
    let prompt = "Find the cause of: the total\n\nThen fix it.";
    assert!(place.prompts()[0].contains(prompt), "{:?}", place.prompts());
    let said = &c["messages"][0];
    assert_eq!(
        (&said["text"], &said["command"]),
        (&json!("/fix the total"), &json!("/fix"))
    );
    let typed = json!({ "text": "the total", "typed": true });
    assert_eq!(said["prompt"][1], typed);
    assert_eq!(c["title"], "/fix the total");
    // What is told of the past is what the model got.
    place.says("Yes.");
    let c = place.talk(&id, "sure?");
    assert!(place.pasts()[1].as_ref().unwrap().contains(prompt));
    let plain = &c["messages"][2];
    assert_eq!(
        (&plain["command"], &plain["prompt"]),
        (&json!(""), &json!([]))
    );
}

#[test]
fn a_request_asked_again_follows_the_file_as_it_is_now() {
    let place = Place::new();
    command(&place, "fix", "Fix it.");
    let id = place.conversation("~/project");
    place.says("Done.");
    let c = place.talk(&id, "/fix");
    command(&place, "fix", "Fix it well.");
    place.says("Done.");
    place.act(&id, "replay", &json!({ "at": c["messages"][0]["at"] }));
    let c = place.rest(&id);
    assert_eq!(log(&c), ["/fix", "Done."]);
    assert!(place.prompts()[1].contains("Fix it well."));
}

#[test]
fn a_command_said_while_it_works_is_read_as_its_prompt() {
    let place = Place::new();
    command(&place, "blue", "Make everything blue.");
    let id = place.conversation("~/project");
    let (go, wait) = mpsc::channel::<()>();
    let (tell, told) = mpsc::channel::<Option<String>>();
    place.tells(move |_, hear, _| {
        wait.recv().unwrap();
        tell.send(step(hear, "read a")).unwrap();
        Ok("Done.".into())
    });
    place.act(&id, "messages", &json!({ "text": "a page" }));
    let c = place.act(&id, "messages", &json!({ "text": "/blue" }));
    assert_eq!(c["composer"]["waiting"][0]["text"], "/blue");
    go.send(()).unwrap();
    assert!(
        told.recv()
            .unwrap()
            .unwrap()
            .contains("Make everything blue.")
    );
    let c = place.rest(&id);
    // After what was done before it was read.
    let said = &c["messages"][2];
    assert_eq!(
        (&said["text"], &said["command"]),
        (&json!("/blue"), &json!("/blue"))
    );
}

#[test]
fn commands_said_too_late_are_answered_together() {
    let place = Place::new();
    command(&place, "blue", "Make everything blue.");
    let id = place.conversation("~/project");
    let (go, wait) = mpsc::channel::<()>();
    place.does(move |_, _| {
        wait.recv().unwrap();
        Ok("Done.".into())
    });
    place.act(&id, "messages", &json!({ "text": "a page" }));
    place.act(&id, "messages", &json!({ "text": "with a title" }));
    place.act(&id, "messages", &json!({ "text": "/blue" }));
    place.says("All done.");
    go.send(()).unwrap();
    let c = place.until(&id, |c| log(c).last() == Some(&"All done."));
    assert_eq!(log(&c)[2], "with a title\n\n/blue");
    assert!(place.prompts()[1].contains("with a title\n\nMake everything blue."));
}

#[test]
fn a_plan_is_written_from_the_prompt() {
    let place = Place::new();
    command(&place, "shop", "Build a shop that sells $ARGUMENTS.");
    let id = place.conversation("~/project");
    place.says("Hello.");
    place.talk(&id, "hello");
    place.act(&id, "handoff", &json!({ "text": "/shop hats" }));
    let c = place.rest(&id);
    assert!(place.prompts()[1].contains("The user just said: Build a shop that sells hats."));
    assert_eq!(c["messages"][2]["command"], "/shop");
}

#[test]
fn a_name_that_calls_nothing_is_refused_and_a_path_is_not() {
    let place = Place::new();
    let id = place.conversation("~/project");
    for text in ["/fix", "/new", "/model qwen"] {
        let path = format!("/api/conversations/{id}/messages");
        let refused = place.post(&path, &json!({ "text": text }));
        assert_eq!(refused.status, 400, "{text}");
    }
    assert_eq!(log(&place.show(&id)), [""; 0]);
    let first = json!({ "source": "~/project", "text": "/fix" });
    assert_eq!(place.post("/api/conversations", &first).status, 400);
    let tree = place.get("/api/conversations").body;
    let sessions = tree["projects"][0]["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 1, "nothing is left of a refused start");
    place.says("I see.");
    let c = place.talk(&id, "/etc/hosts is wrong");
    assert_eq!(log(&c), ["/etc/hosts is wrong", "I see."]);
}

#[test]
fn the_list_follows_where_one_is() {
    let place = Place::new();
    command(&place, "fix", "Fix it.");
    let id = place.conversation("~/project");
    let menu = |query: &str| place.get(&format!("/api/commands?{query}")).body;
    let here = menu(&format!("typed=/&id={id}"));
    assert_eq!(offered(&here), ["/model", "/compact", "/fix"]);
    assert_eq!(
        offered(&menu("typed=/&folder=~/project")),
        ["/model", "/fix"]
    );
    assert_eq!(offered(&menu("typed=/")), ["/model"]);
    let written = menu(&format!("typed=/fix%20it&id={id}"));
    assert_eq!(offered(&written), [""; 0]);
    assert_eq!(written["command"]["path"], ".claude/commands/fix.md");
    assert_eq!(place.get("/api/commands?typed=/&id=nobody").status, 404);
}

#[test]
fn the_last_command_called_comes_first_in_every_session() {
    let place = Place::new();
    command(&place, "ask", "Ask.");
    command(&place, "fix", "Fix it.");
    let id = place.conversation("~/project");
    place.says("Fixed.");
    place.talk(&id, "/fix");
    let other = place.conversation("~/project");
    let menu = place.get(&format!("/api/commands?typed=/&id={other}")).body;
    let offered = offered(&menu);
    assert_eq!(
        (offered[0].as_str(), offered.last().unwrap().as_str()),
        ("/fix", "/ask")
    );
}

#[test]
fn a_file_is_named_from_the_copy_or_from_the_folder_to_come() {
    let place = Place::new();
    let project = place.project();
    fs::create_dir_all(project.join("node_modules")).unwrap();
    for name in ["plan.md", "my-secrets-plan.md", "node_modules/plan.js"] {
        fs::write(project.join(name), "x").unwrap();
    }
    let id = place.conversation("~/project");
    place.writes("made/plan.html", "x", "Done.");
    place.talk(&id, "a page");
    let menu = |query: &str| place.get(&format!("/api/commands?{query}")).body;
    let here = menu(&format!("typed=@plan&id={id}"));
    assert_eq!(offered(&here), ["plan.html", "plan.md"]);
    let first = &here["picks"][0];
    assert_eq!(
        (&first["what"], &first["from"], &first["act"]["text"]),
        (&json!("made"), &json!("changed"), &json!("made/plan.html "))
    );
    let coming = menu("typed=@plan&folder=~/project");
    assert_eq!(offered(&coming), ["plan.md"]);
    assert_eq!(offered(&menu("typed=@plan")), [""; 0]);
    assert_eq!(place.get("/api/commands?typed=@a&id=nobody").status, 404);
    assert_eq!(place.get("/api/commands?typed=@a&folder=/etc").status, 400);
}

#[test]
fn a_request_is_kept_as_a_command() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.says("Three things.");
    let c = place.talk(&id, "Read the page.");
    let offers = c["messages"][0]["offers"].as_array().unwrap();
    assert!(offers.iter().any(|offer| offer["kind"] == "keep"));
    let new = json!({ "id": id, "name": "page", "what": "Read a page", "text": "Read $ARGUMENTS.", "scope": "project" });
    let kept = place.post("/api/commands", &new);
    assert_eq!((kept.status, &kept.body["call"]), (201, &json!("/page")));
    assert_eq!(place.post("/api/commands", &new).status, 409);
    let file = place.project().join(".claude/commands/page.md");
    assert!(
        fs::read_to_string(file)
            .unwrap()
            .contains("Read $ARGUMENTS.")
    );
    place.says("Two.");
    let c = place.talk(&id, "/page the cart");
    assert!(place.prompts()[1].contains("Read the cart."));
    let offers = c["messages"][2]["offers"].as_array().unwrap();
    assert!(offers.iter().all(|offer| offer["kind"] != "keep"));
}
