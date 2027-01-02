//! What went in the folder: looked at again, and taken back.

use std::fs;

use serde_json::{Value, json};

use super::place::{Place, log};
use crate::review::git::tests::{git, repository};

/// A session whose agent changed `a.txt`, made `new/b.txt`, and whose files were accepted.
fn filed(place: &Place, commit: &Value) -> String {
    let id = place.conversation("~/project");
    place.does(|work, _| {
        fs::write(work.join("a.txt"), "two\n").unwrap();
        fs::create_dir_all(work.join("new")).unwrap();
        fs::write(work.join("new/b.txt"), "b\n").unwrap();
        Ok("ok".into())
    });
    place.talk(&id, "change it");
    let answer = place.post(&format!("/api/conversations/{id}/accept"), commit);
    assert_eq!(answer.status, 200, "{answer:?}");
    id
}

/// Takes back the newest files that went.
fn undo(place: &Place, id: &str) -> super::place::Answer {
    let newest = place.show(id)["filed"][0]["id"].clone();
    place.post(
        &format!("/api/conversations/{id}/undo"),
        &json!({ "filed": newest }),
    )
}

fn commit() -> Value {
    json!({ "commit": { "message": "feat: change\n\nwhy", "branch": "main" } })
}

#[test]
fn what_went_is_still_there_to_look_at() {
    let place = Place::new();
    let id = filed(&place, &json!({}));
    let c = place.show(&id);
    assert!(c["approval"].is_null());
    let went = &c["filed"][0];
    assert_eq!(
        (&went["title"], &went["can_undo"]),
        (&json!("2 files"), &json!(true))
    );
    assert_eq!(went["tree"][1]["path"], "a.txt");
    let said = c["messages"].as_array().unwrap().last().unwrap();
    assert_eq!(said["offers"][0]["kind"], "see");
    let diff = |path: &str| {
        let name = went["id"].as_str().unwrap();
        place.get(&format!(
            "/api/conversations/{id}/diff?path={path}&filed={name}"
        ))
    };
    let shown = diff("a.txt").body["diff"].as_str().unwrap().to_owned();
    assert!(shown.contains("-one") && shown.contains("+two"), "{shown}");
    assert_eq!(diff("../../c.json").status, 404);
}

#[test]
fn the_last_files_come_back_and_wait_again() {
    let place = Place::new();
    let id = filed(&place, &json!({}));
    assert_eq!(undo(&place, &id).status, 200);
    let folder = place.project();
    assert_eq!(fs::read_to_string(folder.join("a.txt")).unwrap(), "one\n");
    assert!(!folder.join("new/b.txt").exists());
    let c = place.show(&id);
    assert_eq!(
        (&c["approval"]["count"], &c["filed"][0]["undone"]),
        (&json!(2), &json!(true))
    );
    assert!(log(&c).join("\n").contains("Taken back: ~/project"));
    assert_eq!(undo(&place, &id).status, 409, "once is enough");
    let again = place.post(&format!("/api/conversations/{id}/accept"), &json!({}));
    assert_eq!(again.status, 200);
    assert_eq!(fs::read_to_string(folder.join("a.txt")).unwrap(), "two\n");
}

#[test]
fn nothing_is_taken_back_over_what_the_user_wrote_since() {
    let place = Place::new();
    let id = filed(&place, &json!({}));
    fs::write(place.project().join("new/b.txt"), "mine\n").unwrap();
    let refused = undo(&place, &id);
    assert_eq!(refused.status, 409);
    assert!(
        refused.body["error"]
            .as_str()
            .unwrap()
            .contains("new/b.txt")
    );
    assert_eq!(
        fs::read_to_string(place.project().join("a.txt")).unwrap(),
        "two\n"
    );
}

#[test]
fn files_that_went_without_asking_ask_from_then_on() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.act(&id, "settings", &json!({ "filing": "session" }));
    place.writes("a.txt", "two\n", "ok");
    place.talk(&id, "change it");
    place.until(&id, |c| c["filed"][0]["can_undo"] == true);
    assert_eq!(undo(&place, &id).status, 200);
    let c = place.show(&id);
    assert!(
        c["approval"]["count"] == 1
            && log(&c)
                .join("\n")
                .contains("nothing goes there without asking")
    );
    place.says("nothing more");
    place.talk(&id, "thanks");
    assert_eq!(
        fs::read_to_string(place.project().join("a.txt")).unwrap(),
        "one\n"
    );
}

#[test]
fn a_commit_is_taken_back_until_others_have_it() {
    let place = Place::new();
    let folder = place.project();
    repository(&folder);
    let id = filed(&place, &commit());
    assert_eq!(
        place.show(&id)["filed"][0]["push"],
        "",
        "nowhere to send it"
    );
    fs::write(folder.join("mine.txt"), "m").unwrap();
    git(&folder, &["add", "mine.txt"]);
    assert_eq!(undo(&place, &id).status, 200);
    assert_eq!(git(&folder, &["log", "--format=%s"]), "feat: first\n");
    assert_eq!(git(&folder, &["status", "--porcelain"]), "A  mine.txt\n");
    let c = place.show(&id);
    assert_eq!(c["approval"]["message"], "feat: change\n\nwhy");

    let away = tempfile::tempdir().unwrap();
    git(away.path(), &["init", "--quiet", "--bare"]);
    git(
        &folder,
        &["remote", "add", "origin", away.path().to_str().unwrap()],
    );
    place.post(&format!("/api/conversations/{id}/accept"), &commit());
    let offered = |place: &Place| {
        let newest = place.show(&id)["filed"][0].clone();
        (newest["push"].clone(), newest["can_undo"].clone())
    };
    assert_eq!(
        offered(&place),
        (json!("git push -u origin HEAD"), json!(true))
    );
    git(&folder, &["push", "--quiet", "-u", "origin", "HEAD"]);
    assert_eq!(offered(&place), (json!(""), json!(false)));
    let refused = undo(&place, &id);
    assert!(
        refused.body["error"]
            .as_str()
            .unwrap()
            .contains("pushed already"),
        "{refused:?}"
    );
    assert_eq!(fs::read_to_string(folder.join("a.txt")).unwrap(), "two\n");
}

#[test]
fn a_commit_under_another_one_stays() {
    let place = Place::new();
    let folder = place.project();
    repository(&folder);
    let id = filed(&place, &commit());
    git(
        &folder,
        &["commit", "--quiet", "--allow-empty", "--message=mine"],
    );
    let refused = undo(&place, &id);
    assert!(
        refused.status == 409
            && refused.body["error"]
                .as_str()
                .unwrap()
                .contains("after this one")
    );
}
