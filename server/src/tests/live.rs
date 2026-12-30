//! What the agent does, seen while it happens and opened afterwards.

use std::io::{BufRead, BufReader};
use std::sync::mpsc;
use std::time::Duration;

use fennec_core::step::{Detail, Form, Gave};
use fennec_engine::protocol::Report;
use serde_json::{Value, json};

use super::place::{Place, log};
use crate::engine::Hear;

/// Says something, whole.
fn say(hear: &mut Hear, text: &str) {
    hear(Report::Said { text: text.into() });
}

/// Starts a step.
fn begin(hear: &mut Hear, text: &str) {
    hear(Report::Step { text: text.into() });
}

/// What a step showed.
fn opened(place: &Place, id: &str, row: &Value) -> Value {
    place
        .get(&format!("/api/conversations/{id}/steps/{}", row["id"]))
        .body
}

#[test]
fn a_page_that_opens_late_sees_all_that_happens_and_the_log_keeps_it() {
    let place = Place::new();
    let id = place.conversation("");
    let (go, wait) = mpsc::channel::<()>();
    place.tells(move |_, hear, _| {
        say(hear, "I test. [[NE");
        begin(hear, "shell npm test");
        hear(Report::Printed { text: "one".into() });
        wait.recv().unwrap();
        hear(Report::Done {
            ms: 1500,
            gave: Gave::Exit { code: Some(1) },
            detail: Detail::new(Form::Output, "one\ntwo"),
        });
        hear(Report::Wrote {
            tokens: 90,
            ms: 1000,
        });
        say(hear, "It fails.");
        Ok("It fails.".into())
    });
    place.act(&id, "messages", &json!({ "text": "test" }));
    let c = place.until(&id, |c| c["live"]["rows"][2]["printed"] == "one");
    assert_eq!(
        (&c["live"]["line"], &c["live"]["rows"][1]),
        (
            &json!("Running the tests"),
            &json!({ "row": "words", "text": "I test." })
        )
    );
    assert_eq!(log(&c).len(), 1, "nothing is in the log before the end");
    go.send(()).unwrap();
    let c = place.rest(&id);
    let answer = &c["messages"][1];
    assert_eq!(
        (&c["live"], &answer["text"]),
        (&Value::Null, &json!("It fails."))
    );
    assert_eq!(answer["speed"], "90 tokens/s");
    let row = &answer["work"]["rows"][2];
    assert_eq!((&row["state"], &row["open"]), (&json!("bad"), &json!(true)));
    assert_eq!(opened(&place, &id, row)["text"], "one\ntwo");
    assert_eq!(answer["work"]["rows"].as_array().unwrap().len(), 3);
}

#[test]
fn a_stop_in_the_middle_of_a_step_keeps_what_was_done() {
    let place = Place::new();
    let id = place.conversation("");
    place.tells(|_, hear, stop| {
        say(hear, "I wait.");
        begin(hear, "shell sleep 60");
        hear(Report::Printed {
            text: "so far".into(),
        });
        stop.wait(Duration::from_secs(20));
        Err("cut".into())
    });
    place.act(&id, "messages", &json!({ "text": "wait" }));
    place.until(&id, |c| c["live"]["rows"][2]["printed"] == "so far");
    place.act(&id, "stop", &json!({}));
    let c = place.rest(&id);
    assert_eq!(log(&c)[1], "Stopped.");
    let row = &c["messages"][1]["work"]["rows"][2];
    assert_eq!(row["gives"][0]["text"], "stopped");
    let detail = opened(&place, &id, row);
    assert_eq!(
        (&detail["title"], &detail["text"]),
        (&json!("sleep 60"), &json!("so far"))
    );
}

#[test]
fn details_follow_their_message() {
    let place = Place::new();
    let id = place.conversation("");
    for text in ["one", "two"] {
        place.says(text);
        place.talk(&id, text);
    }
    let c = place.show(&id);
    let row = |c: &Value, at: usize| c["messages"][at]["work"]["rows"][0].clone();
    let (first, second) = (row(&c, 1), row(&c, 3));
    assert_ne!(first["id"], second["id"]);
    let fork = place.post(
        &format!("/api/conversations/{id}/fork"),
        &json!({ "at": c["messages"][1]["at"] }),
    );
    let fork_id = fork.body["id"].as_str().unwrap();
    assert_eq!(
        opened(&place, fork_id, &row(&fork.body, 1))["text"],
        "a.txt"
    );
    // Going back drops what was below, and its details with the next turn.
    place.says("again");
    place.act(&id, "replay", &json!({ "at": c["messages"][2]["at"] }));
    let c = place.rest(&id);
    assert!(opened(&place, &id, &second)["error"].is_string());
    assert_eq!(opened(&place, &id, &row(&c, 3))["text"], "a.txt");
    assert_eq!(opened(&place, &id, &first)["text"], "a.txt");
}

#[test]
fn an_open_page_is_told_without_reading_again() {
    let place = Place::new();
    let id = place.conversation("");
    let url = format!(
        "http://127.0.0.1:{}/api/events?key={}",
        place.port,
        place.key()
    );
    let mut answer = ureq::get(url).call().unwrap();
    let events = BufReader::new(answer.body_mut().as_reader());
    place.tells(|_, hear, stop| {
        for piece in ["He", "llo"] {
            say(hear, piece);
            stop.wait(Duration::from_millis(250));
        }
        Ok("Hello".into())
    });
    place.act(&id, "messages", &json!({ "text": "hi" }));
    let mut told = events.lines().map_while(Result::ok).filter_map(|line| {
        let event: Value = serde_json::from_str(line.strip_prefix("data:")?.trim()).ok()?;
        event["live"]["rows"][1]["text"].as_str().map(str::to_owned)
    });
    assert_eq!(
        [told.next(), told.next()],
        ["He", "Hello"].map(|text| Some(text.into()))
    );
}
