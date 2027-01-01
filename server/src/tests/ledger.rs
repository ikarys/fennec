//! What a project took: every turn adds to it, and only its own removal takes it away.

use std::fs;

use fennec_core::spent::Spent;
use serde_json::{Value, json};

use super::factory::{give, hire, post};
use super::place::{Place, done};
use crate::store::now;

/// Says something in a conversation whose tokens then come to this.
fn talk(place: &Place, id: &str, input: u64, output: u64) {
    place.spends(input, output);
    place.says("answered");
    place.talk(id, "go");
}

/// The tokens of the project.
fn tokens(place: &Place) -> (u64, u64) {
    let Spent { input, output, .. } = place.total();
    (input, output)
}

/// What the popup of the project says.
fn line(place: &Place) -> Value {
    place.get("/api/conversations").body["projects"][0]["spent"].clone()
}

#[test]
fn a_deleted_session_takes_nothing_away_and_the_next_turn_adds_only_itself() {
    let place = Place::new();
    let (one, two) = (
        place.conversation("~/project"),
        place.conversation("~/project"),
    );
    assert_eq!(line(&place)["counts"], json!([]));
    talk(&place, &one, 10, 5);
    talk(&place, &two, 20, 7);
    let before = place.total();
    assert_eq!((before.input, before.output), (30, 12));
    assert!(before.agent > 0);
    let lines = place.ledger();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].at <= lines[1].at && now() - lines[1].at < 60.0);
    assert!(lines[0].model.starts_with("Fennec:"), "{lines:?}");

    place.act(&two, "remove", &json!({}));
    assert_eq!(place.total(), before);
    talk(&place, &one, 13, 6);
    assert_eq!(tokens(&place), (33, 13));
    let said = line(&place);
    assert_eq!(said["counts"][1]["total"], "46", "{said}");
    assert_eq!(said["counts"][1]["parts"][0]["amount"], "33", "{said}");
}

#[test]
fn the_time_of_the_user_goes_from_an_answer_to_their_reply() {
    let place = Place::new();
    let id = place.conversation("~/project");
    talk(&place, &id, 10, 5);
    assert_eq!(place.total().user, 0);
    place.alter(&id, |c| c.messages.iter_mut().for_each(|m| m.at -= 60.0));
    talk(&place, &id, 10, 5);
    let user = place.total().user;
    assert!((60_000..75_000).contains(&user), "{user}");
}

#[test]
fn a_work_of_the_factory_adds_to_the_same_total_and_can_be_removed() {
    let place = Place::new();
    let id = place.conversation("~/project");
    talk(&place, &id, 10, 5);
    let session = place.total();
    let team = hire(&place);
    place.spends(100, 9);
    place.says(done("a.txt says one"));
    let work = give(&place, &team[3]);
    place.rest(&work);
    let both = place.total();
    assert_eq!((both.input, both.output), (110, 14));
    assert_eq!(both.agent, session.agent);
    assert!(both.factory > 0);
    post(&place, &format!("works/{work}/remove"), &json!({}));
    assert_eq!(place.total(), both);
}

#[test]
fn a_fork_does_not_count_what_it_comes_with() {
    let place = Place::new();
    let id = place.conversation("~/project");
    talk(&place, &id, 10, 5);
    let at = place.show(&id)["messages"][1]["at"].clone();
    let path = format!("/api/conversations/{id}/fork");
    let fork = place.post(&path, &json!({ "at": at })).body;
    talk(&place, fork["id"].as_str().unwrap(), 14, 6);
    assert_eq!(tokens(&place), (14, 6));
}

#[test]
fn what_is_older_than_the_ledger_is_counted_once() {
    let place = Place::new();
    let id = place.conversation("~/project");
    talk(&place, &id, 10, 5);
    let (mut took, mut at) = (0, 0.0);
    place.alter(&id, |c| {
        c.counted = None;
        c.messages[1].at -= 86_400.0;
        (took, at) = (c.messages[1].took.unwrap().ms, c.messages[1].at);
    });
    fs::remove_file(place.copy(".", "ledger.jsonl")).unwrap();

    let place = place.restart();
    let caught = Spent {
        agent: took,
        input: 10,
        output: 5,
        ..Spent::default()
    };
    assert_eq!(place.total(), caught);
    let line = &place.ledger()[0];
    assert_eq!((line.at, line.model.as_str()), (at, ""));
    assert_eq!(place.restart().total(), caught);
}

#[test]
fn a_project_that_is_removed_starts_again_from_nothing() {
    let place = Place::new();
    let id = place.conversation("~/project");
    talk(&place, &id, 10, 5);
    let gone = json!({ "key": place.project() });
    assert_eq!(place.post("/api/projects/remove", &gone).status, 200);
    assert_eq!(place.total(), Spent::default());

    let again = place.conversation("~/project");
    assert_eq!(line(&place)["counts"], json!([]));
    talk(&place, &again, 3, 1);
    assert_eq!(tokens(&place), (3, 1));
}

#[test]
fn the_page_shows_what_was_counted_and_refuses_what_it_does_not_know() {
    let place = Place::new();
    let id = place.conversation("~/project");
    talk(&place, &id, 1000, 50);
    let page = place.get("/api/insight").body;
    assert_eq!(page["charts"][1]["total"], "1.1k", "{page}");
    assert_eq!(page["charts"][0]["bars"].as_array().unwrap().len(), 30);
    assert_eq!(page["tables"][0]["rows"][0]["name"], "project", "{page}");
    let other = place.get("/api/insight?period=7&project=/nowhere").body;
    assert_eq!(other["charts"], json!([]), "{other}");
    assert_eq!(place.get("/api/insight?period=1000000").status, 400);
}
