//! Several works under way at once, as many as the user wants.

use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use fennec_core::factory::agent::{Rights, Wake};
use serde_json::{Value, json};

use crate::review::git::tests::{git, repository};
use crate::tests::factory::{awake, give, hire, post, soon, waits};
use crate::tests::place::{Place, done, plan};

/// Longer than the line takes to start a work.
const A_WHILE: Duration = Duration::from_millis(700);
/// An answer that pleases who judges, and who asks for a commit message.
const FINE: &str = r#"{"ok": true, "why": "fine", "analysis": "a", "message": "feat: b"}"#;

/// Changes how many can be under way at once.
fn allow(place: &Place, works: usize) {
    post(place, "at-once", &json!({ "works": works }));
}

/// Three works of who only reads, whose turns wait to be let go. Gives their ids, and what lets each turn go.
fn three(place: &Place) -> (Vec<String>, Vec<Sender<()>>) {
    let team = hire(place);
    place.team(|team| team.agents[3].may.run = false);
    let turns = ["b", "c", "d"].map(|path| waits(place, path, done("read")));
    let works = (0..3).map(|_| give(place, &team[3])).collect();
    (works, turns.into())
}

/// How many of them are in each of these phases.
fn count(place: &Place, works: &[String], phases: [&str; 3]) -> [usize; 3] {
    let now: Vec<Value> = works
        .iter()
        .map(|id| place.show(id)["phase"].clone())
        .collect();
    phases.map(|phase| now.iter().filter(|one| **one == phase).count())
}

const PHASES: [&str; 3] = ["done", "working", "queued"];

#[test]
fn as_many_works_as_wanted_go_at_once_and_fewer_stops_none() {
    let place = Place::new();
    for refused in [0, 9] {
        let wanted = json!({ "works": refused });
        assert_eq!(place.post("/api/factory/at-once", &wanted).status, 409);
    }
    allow(&place, 2);
    let (works, turns) = three(&place);
    soon(|| place.prompts().len() == 2);
    thread::sleep(A_WHILE);
    assert_eq!(count(&place, &works, PHASES), [0, 2, 1]);
    let screen = place.get("/api/factory").body;
    assert_eq!(screen["status"], "Vera works, 1 in line");
    assert_eq!(screen["at_once"][1]["on"], true);
    // Both go on, and the third one waits for both.
    allow(&place, 1);
    turns[0].send(()).unwrap();
    soon(|| count(&place, &works, PHASES)[0] == 1);
    thread::sleep(A_WHILE);
    assert_eq!(count(&place, &works, PHASES), [1, 1, 1]);
    turns[1].send(()).unwrap();
    soon(|| place.prompts().len() == 3);
    assert_eq!(count(&place, &works, PHASES), [2, 1, 0]);
    turns[2].send(()).unwrap();
    soon(|| count(&place, &works, PHASES)[0] == 3);
}

#[test]
fn more_places_start_what_waits_at_once() {
    let place = Place::new();
    let (works, turns) = three(&place);
    soon(|| place.prompts().len() == 1);
    thread::sleep(A_WHILE);
    assert_eq!(count(&place, &works, PHASES), [0, 1, 2]);
    allow(&place, 3);
    soon(|| count(&place, &works, PHASES) == [0, 3, 0]);
    turns.iter().for_each(|turn| turn.send(()).unwrap());
    soon(|| count(&place, &works, PHASES)[0] == 3);
}

#[test]
fn stopping_one_leaves_the_other_at_work() {
    let place = Place::new();
    allow(&place, 2);
    let team = hire(&place);
    for _ in 0..2 {
        place.does(|_, stop| {
            stop.wait(Duration::from_secs(10));
            Err("stopped".into())
        });
    }
    let works = [0, 1].map(|_| give(&place, &team[3]));
    soon(|| place.prompts().len() == 2);
    place.act(&works[0], "stop", &json!({}));
    place.rest(&works[0]);
    thread::sleep(A_WHILE);
    assert_eq!(place.show(&works[1])["phase"], "working");
    place.act(&works[1], "stop", &json!({}));
    place.rest(&works[1]);
}

#[test]
fn a_session_takes_the_free_place_beside_a_work_of_the_factory() {
    let place = Place::new();
    allow(&place, 2);
    let team = hire(&place);
    place.team(|team| team.agents[3].may.run = false);
    let go = waits(&place, "b", done("read"));
    let work = give(&place, &team[3]);
    soon(|| place.prompts().len() == 1);
    let id = place.conversation("~/project");
    place.says(plan("true", &json!([])));
    place.hand_over(&id);
    place.until(&id, |c| c["phase"] == "ready");
    place.writes("a.txt", "two\n", done("changed"));
    place.says(FINE);
    place.act(&id, "start", &json!({}));
    assert_eq!(place.rest(&id)["phase"], "done");
    assert_eq!(place.show(&work)["phase"], "working");
    go.send(()).unwrap();
    assert_eq!(place.rest(&work)["phase"], "done");
}

#[test]
fn two_works_that_end_together_both_commit_in_the_same_repository() {
    let place = Place::new();
    repository(&place.project());
    allow(&place, 2);
    hire(&place);
    let commits = Rights {
        write: true,
        run: true,
        commit: true,
    };
    let agent = awake(&place, Wake::Work, commits);
    let turns = ["c", "d"].map(|path| waits(&place, path, done("wrote it")));
    for _ in 0..4 {
        place.says(FINE);
    }
    for _ in 0..2 {
        post(&place, &format!("agents/{agent}/run"), &json!({}));
    }
    soon(|| place.prompts().len() == 2);
    turns.iter().for_each(|turn| turn.send(()).unwrap());
    let subjects = || git(&place.project(), &["log", "--format=%s"]);
    soon(|| subjects().matches("feat: b").count() == 2);
    for file in ["c", "d"] {
        assert!(place.project().join(file).exists(), "{file}");
    }
}
