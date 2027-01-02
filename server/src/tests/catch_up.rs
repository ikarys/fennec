//! A session or a work brought up to date with the folder of the user, while changes of its agent wait.

use std::fs;

use serde_json::{Value, json};

use super::place::{Place, done, log, plan};
use crate::review::git::tests::{git, repository};

/// What the user has in `a.txt` before anyone changes it.
const START: &str = "1\n2\n3\n4\n5\n";

/// A session on a repository whose agent changed the first line of `a.txt`.
fn begun(place: &Place) -> String {
    fs::write(place.project().join("a.txt"), START).unwrap();
    repository(&place.project());
    fs::write(place.project().join("a.txt"), START).unwrap();
    let id = place.conversation("~/project");
    place.writes("a.txt", "agent\n2\n3\n4\n5\n", "ok");
    place.talk(&id, "change it");
    id
}

/// The user writes `a.txt` in their folder, and commits it.
fn mine(place: &Place, text: &str) {
    fs::write(place.project().join("a.txt"), text).unwrap();
    git(
        &place.project(),
        &["commit", "--quiet", "--all", "--message=mine"],
    );
}

fn catch_up(place: &Place, id: &str) -> Value {
    place.act(id, "refresh", &json!({}));
    place.rest(id)
}

fn commit(place: &Place, id: &str) -> super::place::Answer {
    let body = json!({ "commit": { "message": "feat: both", "branch": "main" } });
    place.post(&format!("/api/conversations/{id}/accept"), &body)
}

fn read(place: &Place) -> String {
    fs::read_to_string(place.project().join("a.txt")).unwrap()
}

/// A finished work, proved by a command, which changed `a.txt`.
fn finished(place: &Place, check: &str) -> String {
    let id = place.conversation("~/project");
    place.says(plan(check, &json!([])));
    place.hand_over(&id);
    place.until(&id, |c| c["phase"] == "ready");
    place.writes("a.txt", "two\n", done("changed"));
    place.says(r#"{"removed": []}"#);
    place.act(&id, "start", &json!({}));
    place.until(&id, |c| c["phase"] == "done" && c["busy"] == false);
    id
}

#[test]
fn a_file_changed_on_both_sides_is_committed_with_both_changes() {
    let place = Place::new();
    let id = begun(&place);
    mine(&place, "1\n2\n3\n4\nuser\n");
    let card = place.show(&id)["approval"].clone();
    assert_eq!(
        card["behind"],
        "One of these files changed in your folder meanwhile."
    );
    assert_eq!(commit(&place, &id).status, 409);
    let c = catch_up(&place, &id);
    assert_eq!(c["approval"]["behind"], "");
    assert_eq!(
        *log(&c).last().unwrap(),
        "Up to date with your folder: 1 changed file brought in. Changed on both sides and put together: a.txt."
    );
    assert_eq!(read(&place), "1\n2\n3\n4\nuser\n", "only the copy moved");
    assert_eq!(place.prompts().len(), 1, "no model was needed");
    assert_eq!(commit(&place, &id).status, 200);
    assert_eq!(read(&place), "agent\n2\n3\n4\nuser\n");
    assert_eq!(git(&place.project(), &["status", "--porcelain"]), "");
}

#[test]
fn the_agent_puts_together_what_disagrees_and_marks_never_reach_the_folder() {
    let place = Place::new();
    let id = begun(&place);
    mine(&place, "user\n2\n3\n4\n5\n");
    place.says("I did not manage.");
    let c = catch_up(&place, &id);
    let told = place.prompts().pop().unwrap();
    assert!(
        told.contains("`your folder`") && told.ends_with("FILES\na.txt\n"),
        "{told}"
    );
    assert_eq!(
        log(&c)[log(&c).len() - 2..],
        [
            "Put my changes and yours together in a.txt.",
            "I did not manage."
        ]
    );
    let refused = commit(&place, &id);
    assert_eq!(refused.status, 409);
    let why = refused.body["error"].as_str().unwrap();
    assert!(why.starts_with("a.txt still holds your version"), "{why}");
    // Files that go by themselves do not either.
    place.act(&id, "settings", &json!({ "filing": "session" }));
    assert_eq!(read(&place), "user\n2\n3\n4\n5\n");
    place.writes("a.txt", "user and agent\n2\n3\n4\n5\n", "Both.");
    place.talk(&id, "try again");
    place.until(&id, |_| read(&place).starts_with("user and agent"));
}

#[test]
fn a_finished_work_is_proved_again_on_the_folder_as_it_is_now() {
    let place = Place::new();
    let id = finished(&place, "grep -q two a.txt && ! test -e broken");
    fs::write(place.project().join("new.txt"), "user").unwrap();
    place.says(r#"{"removed": ["a line"]}"#);
    let c = catch_up(&place, &id);
    assert_eq!(c["phase"], "done");
    assert_eq!(c["sheet"]["report"]["removed"], json!(["a line"]));
    assert!(log(&c).last().unwrap().ends_with("the proof holds."));
    assert_eq!(
        c["approval"]["count"], 1,
        "what the user made does not wait"
    );
    fs::write(place.project().join("broken"), "user").unwrap();
    let c = catch_up(&place, &id);
    assert_eq!(c["phase"], "off_track");
    assert!(
        log(&c)
            .last()
            .unwrap()
            .ends_with("the proof no longer holds.")
    );
}

#[test]
fn a_finished_work_goes_back_to_work_on_what_disagrees() {
    let place = Place::new();
    let id = finished(&place, "grep -q two a.txt");
    fs::write(place.project().join("a.txt"), "user\n").unwrap();
    place.writes("a.txt", "user, two\n", done("both"));
    place.says(r#"{"removed": []}"#);
    let c = catch_up(&place, &id);
    assert_eq!(c["phase"], "done", "{:?}", log(&c));
    assert!(
        place
            .prompts()
            .iter()
            .any(|told| told.contains("FILES\na.txt"))
    );
    assert_eq!(c["sheet"]["report"]["proof"][0]["trust"], "verified");
    place.act(&id, "accept", &json!({}));
    assert_eq!(read(&place), "user, two\n");
}

#[test]
fn it_is_refused_when_nothing_waits_or_nothing_can_be_followed() {
    let place = Place::new();
    for folder in ["~/project", ""] {
        let id = place.conversation(folder);
        let asked = place.post(&format!("/api/conversations/{id}/refresh"), &json!({}));
        assert_eq!(asked.status, 409, "{asked:?}");
        assert_eq!(place.show(&id)["busy"], false);
    }
}
