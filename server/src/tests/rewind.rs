//! Going back to a message: the same request again, another one in its place, or a session beside.

use serde_json::{Value, json};

use super::place::{Place, log};

/// Two requests answered, each with a file written: the conversation.
fn talked(place: &Place) -> String {
    let id = place.conversation("~/project");
    place.writes("b.txt", "1\n", "one done");
    place.talk(&id, "one");
    place.writes("b.txt", "2\n", "two done");
    place.talk(&id, "two");
    id
}

/// Asks to go back to the message at this place.
fn back(place: &Place, id: &str, action: &str, message: usize, more: &Value) -> (u16, Value) {
    let mut body = json!({ "at": place.show(id)["messages"][message]["at"] });
    if let Some(text) = more.as_str() {
        body["text"] = text.into();
    }
    let done = place.post(&format!("/api/conversations/{id}/{action}"), &body);
    (done.status, done.body)
}

/// What the agent's copy of `b.txt` holds.
fn file(place: &Place, id: &str) -> String {
    std::fs::read_to_string(place.copy(id, "work").join("b.txt")).unwrap()
}

#[test]
fn another_request_takes_the_place_of_one_and_of_what_is_below() {
    let place = Place::new();
    let id = talked(&place);
    place.does(|work, _| {
        assert!(!work.join("b.txt").exists(), "as before the request");
        Ok("other done".into())
    });
    assert_eq!(back(&place, &id, "replay", 0, &json!("other")).0, 200);
    let c = place.rest(&id);
    assert_eq!(log(&c), ["other", "other done"]);
    assert_eq!(
        (&c["title"], &c["approval"]),
        (&json!("other"), &json!(null))
    );
    assert_eq!(place.lengths(), [None, None, Some(0)]);
}

#[test]
fn a_request_left_without_an_answer_is_asked_again_from_the_failure() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.does(|_, _| Err(r#"HTTP 500: {"error": {"message": "no memory"}}"#.into()));
    assert_eq!(
        log(&place.talk(&id, "one")),
        ["one", "Engine error: HTTP 500: no memory"]
    );
    place.says("one done");
    assert_eq!(back(&place, &id, "replay", 1, &json!(null)).0, 200);
    let c = place.rest(&id);
    assert_eq!(log(&c), ["one", "one done"]);
    assert_eq!(c["standing"]["bucket"], "chat");
}

#[test]
fn an_answer_is_asked_again_with_the_same_words() {
    let place = Place::new();
    let id = talked(&place);
    place.does(|work, _| Ok(std::fs::read_to_string(work.join("b.txt")).unwrap()));
    assert_eq!(back(&place, &id, "replay", 3, &json!(null)).0, 200);
    let c = place.rest(&id);
    assert_eq!(log(&c), ["one", "one done", "two", "1"]);
    assert_eq!(place.prompts()[2], "two");
    assert_eq!(
        place.lengths()[2],
        Some(1),
        "the session as it was after one turn"
    );
}

#[test]
fn a_fork_goes_on_beside_and_the_first_one_stays() {
    let place = Place::new();
    let id = talked(&place);
    let (status, fork) = back(&place, &id, "fork", 1, &json!(null));
    assert_eq!((status, log(&fork)), (201, vec!["one", "one done"]));
    assert_eq!(fork["title"], "Fork: one");
    assert_eq!(fork["approval"]["count"], 1);
    let new = fork["id"].as_str().unwrap();
    assert_eq!(
        (file(&place, new), file(&place, &id)),
        ("1\n".into(), "2\n".into())
    );
    assert_eq!(log(&place.show(&id)).len(), 4);

    let (_, asked) = back(&place, &id, "fork", 2, &json!(null));
    assert_eq!(
        asked["composer"]["next"], "two",
        "the request waits to be changed"
    );

    // It can go back by itself.
    place.says("again");
    assert_eq!(back(&place, new, "replay", 0, &json!(null)).0, 200);
    assert_eq!(log(&place.rest(new)), ["one", "again"]);
    assert_eq!(file(&place, &id), "2\n");
}

#[test]
fn a_message_with_no_way_back_and_an_empty_one_are_refused() {
    let place = Place::new();
    let id = talked(&place);
    let refused = |body| {
        let path = format!("/api/conversations/{id}/replay");
        place.post(&path, &body).status
    };
    assert_eq!(refused(json!({ "at": 1.0 })), 409);
    assert_eq!(refused(json!({ "at": 1.0, "text": " " })), 400);
    assert_eq!(log(&place.show(&id)).len(), 4);
}
