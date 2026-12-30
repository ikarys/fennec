//! What a conversation takes of its model, and summing it up.

use std::sync::mpsc;

use fennec_core::step::{COMPACT, Detail, Form, Gave};
use fennec_engine::protocol::Report;
use serde_json::json;

use super::place::{Place, SUM_UP, log};

/// A conversation that holds this many tokens after its first answer.
fn holding(place: &Place, tokens: u64) -> String {
    let id = place.conversation("");
    place.holds(tokens);
    place.says("hello");
    place.talk(&id, "hi");
    id
}

#[test]
fn the_page_says_what_fills_the_model() {
    let place = Place::new();
    let id = place.conversation("");
    assert!(place.show(&id)["context"].is_null());
    let context = format!("/api/conversations/{id}/context");
    assert_eq!(place.get(&context).status, 404, "nothing was said yet");
    place.holds(40_000);
    place.says("hello");
    let c = place.talk(&id, "hi");
    assert_eq!(c["context"]["cost"], "10 in · 5 out");
    let told = place.get(&context).body;
    assert_eq!(
        (&told["held"], &told["blocked"]),
        (&json!("40k"), &json!(""))
    );
    let row = &told["rows"][0];
    assert_eq!(
        (&row["name"], &row["size"]),
        (&json!("Its answers"), &json!("30k"))
    );
}

#[test]
fn a_conversation_is_summed_up_then_goes_on() {
    let place = Place::new();
    let id = holding(&place, 40_000);
    let (go, wait) = mpsc::channel::<()>();
    place.tells(move |_, hear, _| {
        hear(Report::Step {
            text: COMPACT.into(),
        });
        wait.recv().unwrap();
        hear(Report::Done {
            ms: 1,
            gave: Gave::Nothing,
            detail: Detail::new(Form::Plain, "the summary"),
        });
        Ok(String::new())
    });
    let c = place.act(&id, "compact", &json!({}));
    assert_eq!(
        (&c["busy"], &c["context"]["sums_up"]),
        (&json!(true), &json!(true))
    );
    let again = place.post(&format!("/api/conversations/{id}/compact"), &json!({}));
    assert_eq!(
        (again.status, &again.body["error"]),
        (409, &json!("It is summing up"))
    );
    // What is said meanwhile is answered once it is done.
    place.act(&id, "messages", &json!({ "text": "and now?" }));
    place.says("now this");
    place.holds(9_000);
    go.send(()).unwrap();
    let c = place.until(&id, |c| c["busy"] == false && log(c).len() == 5);
    assert_eq!(
        log(&c),
        [
            "hi",
            "hello",
            "Summed up: 40k → 9.0k tokens",
            "and now?",
            "now this"
        ]
    );
    let summed = &c["messages"][2];
    assert_eq!(
        (&summed["summed"], &c["messages"][1]["summed"]),
        (&json!(true), &json!(false))
    );
    assert!(!summed["work"].is_null(), "the summary can be read");
    assert_eq!(place.prompts(), ["hi", SUM_UP, "and now?"]);
    assert_eq!(
        place.sessions()[1..],
        [Some("s1".into()), Some("s1".into())]
    );
}

#[test]
fn a_summary_that_fails_or_is_stopped_changes_nothing() {
    let place = Place::new();
    let id = holding(&place, 40_000);
    place.does(|_, _| Err("the model gave no summary".into()));
    place.act(&id, "compact", &json!({}));
    let c = place.rest(&id);
    assert_eq!(log(&c)[2], "Not summed up: the model gave no summary");
    assert_eq!(c["messages"][2]["failed"], true);
    place.does(|_, stop| {
        stop.wait(std::time::Duration::from_secs(10));
        Err("stopped".into())
    });
    place.act(&id, "compact", &json!({}));
    place.act(&id, "stop", &json!({}));
    assert_eq!(log(&place.rest(&id))[3], "Stopped.");
}

#[test]
fn a_short_conversation_is_not_summed_up() {
    let place = Place::new();
    let id = holding(&place, 3_000);
    let refused = place.post(&format!("/api/conversations/{id}/compact"), &json!({}));
    assert_eq!(refused.body["error"], "Too short to gain anything");
    assert_eq!(place.prompts().len(), 1);
}
