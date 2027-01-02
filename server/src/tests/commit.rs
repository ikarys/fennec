//! The commit made from the card.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::place::{Place, done, log, plan};
use crate::review::git::tests::{git, hook, repository};

/// A conversation on a repository, in which the agent changed `a.txt` and made `b.txt`.
fn changed(place: &Place) -> String {
    repository(&place.project());
    let id = place.conversation("~/project");
    place.does(|work, _| {
        fs::write(work.join("a.txt"), "two\n").unwrap();
        fs::write(work.join("b.txt"), "b\n").unwrap();
        Ok("ok".into())
    });
    place.talk(&id, "change it");
    id
}

/// Commits `paths`, all of them when null.
fn commit(place: &Place, id: &str, paths: &Value) -> super::place::Answer {
    let body = json!({ "paths": paths, "commit": { "message": "feat: change\n\n- it", "branch": "main" } });
    place.post(&format!("/api/conversations/{id}/accept"), &body)
}

fn last_commit(place: &Place) -> String {
    git(
        &place.project(),
        &["log", "-1", "--format=%s", "--name-only"],
    )
}

#[test]
fn chosen_files_are_committed_and_the_rest_waits() {
    let place = Place::new();
    let id = changed(&place);
    let c = place.show(&id);
    assert_eq!(
        c["approval"]["place"],
        json!({ "folder": "~/project", "git": { "branch": "main", "refusal": "" } })
    );
    let answer = commit(&place, &id, &json!(["b.txt"]));
    assert!(
        answer.body["said"]
            .as_str()
            .unwrap()
            .starts_with("Committed on main: feat: change ("),
        "{answer:?}"
    );
    assert_eq!(last_commit(&place), "feat: change\n\nb.txt\n");
    assert_eq!(git(&place.project(), &["status", "--porcelain"]), "");
    assert_eq!(place.show(&id)["approval"]["count"], 1);
}

#[test]
fn nothing_moves_when_the_commit_cannot_be_what_the_user_saw() {
    let place = Place::new();
    let id = changed(&place);
    fs::write(place.project().join("a.txt"), "mine\n").unwrap();
    let refused = commit(&place, &id, &Value::Null);
    assert!(refused.status == 409 && refused.body["error"].as_str().unwrap().contains("a.txt"));
    git(
        &place.project(),
        &["commit", "--quiet", "--all", "--message=mine"],
    );
    let refused = commit(&place, &id, &Value::Null);
    assert!(
        refused.status == 409
            && refused.body["error"]
                .as_str()
                .unwrap()
                .starts_with("You changed a.txt meanwhile")
    );
    git(
        &place.project(),
        &["switch", "--quiet", "--create", "other"],
    );
    let refused = commit(&place, &id, &json!(["b.txt"]));
    assert!(
        refused.body["error"]
            .as_str()
            .unwrap()
            .contains("is now on other, not on main")
    );
    assert!(!place.project().join("b.txt").exists() && !place.show(&id)["busy"].as_bool().unwrap());
}

/// A check that formats `a.txt`, and refuses the commit when it had to.
const FORMATS: &str =
    "grep -q formatted a.txt && exit 0; echo formatted >> a.txt; echo 'lint failed' >&2; exit 1";

#[test]
fn a_refused_commit_moves_nothing_and_can_be_tried_again() {
    let place = Place::new();
    let id = changed(&place);
    hook(&place.project(), FORMATS);
    let answer = commit(&place, &id, &Value::Null);
    assert_eq!(
        (
            answer.status,
            &answer.body["commit"],
            &answer.body["applied"]
        ),
        (200, &Value::Null, &json!([]))
    );
    assert_eq!(answer.body["commit_error"], "lint failed");
    assert_eq!(git(&place.project(), &["status", "--porcelain"]), "");
    let c = place.show(&id);
    assert_eq!(
        (&c["approval"]["count"], &c["busy"]),
        (&json!(2), &json!(false))
    );
    let last = c["messages"].as_array().unwrap().last().unwrap();
    assert_eq!(
        (&last["failed"], &last["offers"]),
        (&json!(true), &json!([]))
    );
    assert!(last["text"].as_str().unwrap().ends_with("\nlint failed"));
    // What the check wrote was not lost: this time it has nothing to say.
    assert!(commit(&place, &id, &Value::Null).body["commit"].is_string());
    assert_eq!(
        git(&place.project(), &["show", "HEAD:a.txt"]),
        "two\nformatted\n"
    );
    assert_eq!(place.show(&id)["approval"], Value::Null);
}

#[test]
fn an_ignored_file_is_put_in_place_and_left_out_of_the_commit() {
    let place = Place::new();
    fs::write(place.project().join(".gitignore"), "b.txt\n").unwrap();
    let id = changed(&place);
    let tree = &place.show(&id)["approval"]["tree"];
    assert_eq!(
        (&tree[1]["name"], &tree[1]["folded"]),
        (&json!("Ignored by git"), &json!(true))
    );
    place.says(r#"{"analysis": "One file.", "message": "feat: a"}"#);
    place.act(&id, "proposal", &json!({}));
    place.rest(&id);
    let asked = place.prompts().pop().unwrap();
    assert!(asked.contains("modified a.txt") && !asked.contains("b.txt"));
    let answer = commit(&place, &id, &Value::Null);
    assert_eq!(answer.body["left_out"], json!(["b.txt"]));
    assert!(last_commit(&place).ends_with("\na.txt\n") && place.project().join("b.txt").exists());
}

#[test]
fn a_message_is_written_on_demand_and_dropped_when_the_files_change() {
    let place = Place::new();
    let id = changed(&place);
    place.says(r#"{"analysis": "Two files.", "message": "feat: two"}"#);
    place.act(&id, "proposal", &json!({}));
    let c = place.rest(&id);
    assert_eq!(
        (&c["approval"]["analysis"], &c["approval"]["message"]),
        (&json!("Two files."), &json!("feat: two"))
    );
    let asked = place.prompts().pop().unwrap();
    assert!(
        asked.contains("modified a.txt\nadded b.txt")
            && asked.contains("feat: first")
            && asked.contains("+two")
    );
    let wrote = asked.lines().find(|line| line.starts_with("Written by"));
    assert_eq!(wrote, Some("Written by, as tool:model: Fennec:script"));
    place.writes("b.txt", "other", "ok");
    assert_eq!(place.talk(&id, "again")["approval"]["message"], "");
}

/// Runs a work that changes `a.txt`, with commits made without asking.
fn work(place: &Place) -> Value {
    worked(place, |_| ())
}

/// The same, with something else done beside.
fn worked(place: &Place, also: fn(&Path)) -> Value {
    let id = place.conversation("~/project");
    place.act(&id, "settings", &json!({ "auto_commit": true }));
    place.says(plan("grep -q two a.txt", &json!([])));
    place.hand_over(&id);
    place.until(&id, |c| c["phase"] == "ready");
    place.does(move |work, _| {
        fs::write(work.join("a.txt"), "two\n").unwrap();
        also(work);
        Ok(done("changed"))
    });
    place.says(r#"{"removed": []}"#);
    place.says(r#"{"analysis": "One file.", "message": "feat: by itself"}"#);
    place.act(&id, "start", &json!({}));
    place.until(&id, |c| c["busy"] == false && log(c).len() > 2)
}

#[test]
fn a_proved_work_is_committed_by_itself_when_the_user_chose_so() {
    let place = Place::new();
    repository(&place.project());
    let c = work(&place);
    assert_eq!(
        (&c["phase"], &c["approval"]),
        (&json!("chat"), &Value::Null)
    );
    assert_eq!(last_commit(&place), "feat: by itself\n\na.txt\n");
}

#[test]
fn a_commit_without_asking_never_deletes_what_git_could_not_give_back() {
    let place = Place::new();
    repository(&place.project());
    let own = place.project().join("data.json");
    fs::write(&own, "[1]").unwrap();
    let c = worked(&place, |work| {
        fs::remove_file(work.join("data.json")).unwrap();
    });
    let said = log(&c).last().unwrap().to_owned();
    assert!(said.contains("it deletes data.json"), "{said}");
    assert_eq!(c["approval"]["tree"][1]["lost"], true);
    assert!(own.exists());
}

#[test]
fn nothing_the_agent_wrote_runs_outside_the_sandbox_before_the_user_read_it() {
    let place = Place::new();
    repository(&place.project());
    hook(&place.project(), "touch ran");
    let c = work(&place);
    assert!(
        log(&c)
            .last()
            .unwrap()
            .starts_with("Not committed by itself: this repository runs programs")
    );
    assert_eq!(
        (&c["phase"], &c["approval"]["message"]),
        (&json!("done"), &json!("feat: by itself"))
    );
    assert!(!place.project().join("ran").exists());
}
