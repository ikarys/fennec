//! What the user says while the agent works.

use std::sync::mpsc;
use std::time::Duration;

use fennec_core::step::{Detail, Form, Gave};
use fennec_engine::protocol::Report;
use serde_json::{Value, json};

use super::place::{Place, log};
use crate::engine::Hear;

/// Runs a step to its end, then asks what was said meanwhile.
pub(super) fn step(hear: &mut Hear, what: &str) -> Option<String> {
    hear(Report::Step { text: what.into() });
    hear(Report::Done {
        ms: 1,
        gave: Gave::Nothing,
        detail: Detail::new(Form::Plain, what),
    });
    hear(Report::Between)?.as_str().map(Into::into)
}

/// Says something, whatever runs.
fn say(place: &Place, id: &str, text: &str) -> Value {
    place.act(id, "messages", &json!({ "text": text }))
}

/// The words that wait.
fn waiting(c: &Value) -> Vec<&str> {
    let waiting = c["composer"]["waiting"].as_array().unwrap();
    waiting
        .iter()
        .map(|said| said["text"].as_str().unwrap())
        .collect()
}

#[test]
fn a_message_is_read_between_two_steps_unless_it_was_taken_back() {
    let place = Place::new();
    let id = place.conversation("");
    let (go, wait) = mpsc::channel::<()>();
    let (tell, told) = mpsc::channel::<Option<String>>();
    place.tells(move |_, hear, _| {
        wait.recv().unwrap();
        tell.send(step(hear, "read a")).unwrap();
        wait.recv().unwrap();
        tell.send(step(hear, "read b")).unwrap();
        Ok("Done.".into())
    });
    say(&place, &id, "do it");
    say(&place, &id, "in red");
    let c = say(&place, &id, "and big");
    assert_eq!(waiting(&c), ["in red", "and big"]);
    let red = json!({ "at": c["composer"]["waiting"][0]["at"] });
    assert_eq!(waiting(&place.act(&id, "unsay", &red)), ["and big"]);
    go.send(()).unwrap();
    let read = told.recv().unwrap().unwrap();
    assert!(
        read.contains("and big") && !read.contains("in red"),
        "{read}"
    );
    let c = place.show(&id);
    assert_eq!(
        (log(&c), waiting(&c)),
        (vec!["do it", "", "and big"], vec![])
    );
    assert_eq!(c["messages"][2]["note"], "read while it worked");
    // What was done before is above these words, and no longer in what runs.
    assert_eq!(c["messages"][1]["work"]["rows"][1]["on"], "a");
    assert_eq!(c["live"]["rows"].as_array().unwrap().len(), 1);
    let late = place.post(&format!("/api/conversations/{id}/unsay"), &red);
    assert_eq!(late.status, 409);
    go.send(()).unwrap();
    assert_eq!(told.recv().unwrap(), None, "it is read once");
    let c = place.rest(&id);
    assert_eq!(log(&c), ["do it", "", "and big", "Done."]);
    let rows = c["messages"][3]["work"]["rows"].as_array().unwrap();
    assert_eq!((rows.len(), &rows[0]["on"]), (1, &json!("b")));
    assert_ne!(rows[0]["id"], c["messages"][1]["work"]["rows"][1]["id"]);
    // The answer is asked again from its request.
    place.says("Again.");
    place.act(&id, "replay", &json!({ "at": c["messages"][3]["at"] }));
    assert_eq!(log(&place.rest(&id)), ["do it", "Again."]);
    assert_eq!(place.prompts()[1], "do it");
}

#[test]
fn a_fork_of_an_answer_keeps_what_was_read_on_the_way() {
    let place = Place::new();
    let id = place.conversation("");
    let (go, wait) = mpsc::channel::<()>();
    place.tells(move |_, hear, _| {
        wait.recv().unwrap();
        step(hear, "read a");
        Ok("Done.".into())
    });
    say(&place, &id, "do it");
    say(&place, &id, "in blue");
    go.send(()).unwrap();
    let c = place.rest(&id);
    let fork = place.post(
        &format!("/api/conversations/{id}/fork"),
        &json!({ "at": c["messages"][3]["at"] }),
    );
    assert_eq!(log(&fork.body), ["do it", "", "in blue", "Done."]);
}

#[test]
fn what_is_said_during_the_last_words_is_the_next_request() {
    let place = Place::new();
    let id = place.conversation("");
    let (go, wait) = mpsc::channel::<()>();
    place.tells(move |_, _, _| {
        wait.recv().unwrap();
        Ok("Done.".into())
    });
    place.says("Blue it is.");
    say(&place, &id, "do it");
    say(&place, &id, "in blue");
    go.send(()).unwrap();
    let c = place.until(&id, |c| log(c).len() == 4);
    assert_eq!(log(&c), ["do it", "Done.", "in blue", "Blue it is."]);
    assert_eq!(c["messages"][2]["note"], "");
    assert_eq!(place.prompts()[1], "in blue");
}

#[test]
fn a_stop_gives_back_what_nobody_read() {
    let place = Place::new();
    let id = place.conversation("");
    place.does(|_, stop| {
        stop.wait(Duration::from_secs(20));
        Err("cut".into())
    });
    say(&place, &id, "long");
    say(&place, &id, "in blue");
    place.act(&id, "stop", &json!({}));
    let c = place.rest(&id);
    assert_eq!(log(&c), ["long", "Stopped."]);
    assert_eq!(
        (&c["composer"]["next"], waiting(&c)),
        (&json!("in blue"), vec![])
    );
    // So does an engine that fails.
    let (go, wait) = mpsc::channel::<()>();
    place.does(move |_, _| {
        wait.recv().unwrap();
        Err("overflow".into())
    });
    say(&place, &id, "again");
    say(&place, &id, "in red");
    go.send(()).unwrap();
    assert_eq!(place.rest(&id)["composer"]["next"], "in red");
    assert_eq!(place.prompts().len(), 2);
}

#[test]
fn a_message_in_a_hurry_stops_what_runs_and_is_answered() {
    let place = Place::new();
    let id = place.conversation("");
    place.does(|_, stop| {
        stop.wait(Duration::from_secs(20));
        Err("cut".into())
    });
    let (go, wait) = mpsc::channel::<()>();
    place.does(move |_, stop| {
        wait.recv().unwrap();
        Ok(if stop.is_set() { "cut" } else { "Blue it is." }.into())
    });
    place.says("Big too.");
    say(&place, &id, "long");
    say(&place, &id, "and big");
    let c = say(&place, &id, "in blue");
    let blue = json!({ "at": c["composer"]["waiting"][1]["at"] });
    assert_eq!(c["composer"]["waiting"][1]["can_hurry"], true);
    place.act(&id, "hurry", &blue);
    let c = place.until(&id, |c| log(c).len() == 3);
    assert_eq!(log(&c), ["long", "Stopped.", "in blue"]);
    assert_eq!(waiting(&c), ["and big"], "the other one still waits");
    let twice = place.post(&format!("/api/conversations/{id}/hurry"), &blue);
    assert_eq!(twice.status, 409);
    go.send(()).unwrap();
    let c = place.until(&id, |c| log(c).len() == 6);
    assert_eq!(
        log(&c)[3..],
        ["Blue it is.", "and big", "Big too."],
        "the stop was for the first answer only"
    );
    assert_eq!(place.prompts(), ["long", "in blue", "and big"]);
}

#[test]
fn what_is_said_while_a_plan_is_written_corrects_it() {
    let place = Place::new();
    let id = place.conversation("");
    let plan = |goal: &str| json!({ "goal": goal, "proof": "p" }).to_string();
    let (go, wait) = mpsc::channel::<()>();
    let (first, second) = (plan("red"), plan("blue"));
    place.tells(move |_, hear, _| {
        wait.recv().unwrap();
        assert_eq!(step(hear, "read a"), None, "a plan is not talked to");
        Ok(first)
    });
    place.says(second);
    place.hand_over(&id);
    let c = say(&place, &id, "in blue");
    assert_eq!(
        c["composer"]["waiting"][0]["when"],
        "read once the plan is written"
    );
    go.send(()).unwrap();
    let c = place.until(&id, |c| c["sheet"]["frame"]["goal"] == "blue");
    assert_eq!(c["phase"], "ready");
    assert!(place.prompts()[1].starts_with("in blue"));
}

#[test]
fn a_plan_is_written_again_at_once_with_a_message_in_a_hurry() {
    let place = Place::new();
    let id = place.conversation("");
    place.does(|_, stop| {
        stop.wait(Duration::from_secs(20));
        Err("cut".into())
    });
    place.says(json!({ "goal": "blue", "proof": "p" }).to_string());
    place.hand_over(&id);
    let c = say(&place, &id, "in blue");
    let wait = &c["composer"]["waiting"][0];
    assert_eq!(wait["can_hurry"], true);
    place.act(&id, "hurry", &json!({ "at": wait["at"] }));
    let c = place.until(&id, |c| c["phase"] == "ready");
    assert_eq!(c["sheet"]["frame"]["goal"], "blue");
    assert!(log(&c).contains(&"in blue") && !log(&c).contains(&"Stopped."));
    let prompts = place.prompts();
    assert!(prompts.len() == 2 && prompts[1].contains("while you wrote the plan: in blue"));
}
