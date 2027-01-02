//! Deciding about files, and the doors of the API.

use std::fs;

use serde_json::json;

use super::place::{Place, log};

#[test]
fn without_a_folder_the_files_are_shown_and_nothing_is_asked() {
    let place = Place::new();
    let id = place.conversation("");
    place.does(|work, _| {
        fs::write(work.join("a.txt"), "a\n").unwrap();
        Ok("ok".into())
    });
    let c = place.talk(&id, "go");
    assert_eq!(
        (&c["approval"]["count"], &c["approval"]["later"]),
        (&json!(1), &json!(true))
    );
    assert_ne!(c["standing"]["bucket"], "needs");
    let folder = c["approval"]["place"]["folder"].as_str().unwrap();
    assert!(folder.ends_with(&format!("{id}/work")), "{folder}");
    let refused = place.post(&format!("/api/conversations/{id}/accept"), &json!({}));
    assert_eq!(refused.status, 409);
}

#[test]
fn chosen_files_go_in_place_and_the_others_keep_waiting() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.does(|work, _| {
        fs::write(work.join("a.txt"), "two\n").unwrap();
        fs::write(work.join("b.txt"), "b\n").unwrap();
        Ok("ok".into())
    });
    place.talk(&id, "go");
    let done = place.act(&id, "accept", &json!({ "paths": ["b.txt"] }));
    assert_eq!(
        (&done["applied"], &done["said"]),
        (
            &json!(["b.txt"]),
            &json!("1 file put in ~/project. 1 file still waiting.")
        )
    );
    assert_eq!(
        fs::read_to_string(place.project().join("a.txt")).unwrap(),
        "one\n"
    );
    assert_eq!(place.show(&id)["approval"]["count"], 1);
    let gone = place.post(
        &format!("/api/conversations/{id}/accept"),
        &json!({ "paths": ["b.txt"] }),
    );
    assert_eq!(gone.status, 409);
    fs::write(place.project().join("a.txt"), "mine\n").unwrap();
    let done = place.act(&id, "accept", &json!({}));
    assert_eq!(
        (&done["conflicts"], &done["applied"]),
        (&json!(["a.txt"]), &json!([]))
    );
    assert_eq!(
        fs::read_to_string(place.project().join("a.txt")).unwrap(),
        "mine\n"
    );
}

#[test]
fn a_deletion_nothing_could_give_back_waits_for_its_own_word() {
    let place = Place::new();
    fs::write(place.project().join("data.json"), "[1]").unwrap();
    let id = place.conversation("~/project");
    let clean = || {
        place.does(|work, _| {
            fs::write(work.join("a.txt"), "two\n").unwrap();
            fs::remove_file(work.join("data.json")).unwrap();
            Ok("ok".into())
        });
        place.talk(&id, "go")
    };
    let c = clean();
    assert_eq!(c["approval"]["lost"], json!(["data.json"]));
    let loss = c["approval"]["loss"].as_str().unwrap();
    assert!(loss.starts_with("data.json would be deleted"), "{loss}");
    // Nobody named the files: all go but this one, and nothing waits any more.
    let done = place.act(&id, "accept", &json!({}));
    assert_eq!(
        (&done["applied"], &done["stays"]),
        (&json!(["a.txt"]), &json!(["data.json"]))
    );
    assert!(done["said"].as_str().unwrap().ends_with("data.json stays."));
    let own = place.project().join("data.json");
    assert_eq!(fs::read_to_string(&own).unwrap(), "[1]");
    assert_eq!(place.show(&id)["approval"], json!(null));
    place.does(|work, _| {
        fs::remove_file(work.join("data.json")).unwrap();
        Ok("ok".into())
    });
    place.talk(&id, "delete it, really");
    place.act(&id, "accept", &json!({ "paths": ["data.json"] }));
    assert!(!own.exists(), "the user said so");
}

#[test]
fn files_that_go_alone_never_delete_what_nothing_could_give_back() {
    let place = Place::new();
    fs::write(place.project().join("data.json"), "[1]").unwrap();
    let id = place.conversation("~/project");
    place.act(&id, "settings", &json!({ "filing": "session" }));
    place.does(|work, _| {
        fs::write(work.join("a.txt"), "two\n").unwrap();
        fs::remove_file(work.join("data.json")).unwrap();
        Ok("ok".into())
    });
    place.act(&id, "messages", &json!({ "text": "go" }));
    let gone = || fs::read_to_string(place.project().join("a.txt")).unwrap() == "two\n";
    let c = place.until(&id, |c| c["busy"] == false && gone());
    assert!(place.project().join("data.json").exists());
    assert_eq!(c["approval"]["lost"], json!(["data.json"]), "it waits");
}

#[test]
fn the_copy_follows_the_folder_until_something_waits() {
    let place = Place::new();
    let id = place.conversation("~/project");
    fs::write(place.project().join("late.txt"), "late").unwrap();
    fs::write(place.project().join(".env"), "KEY=1").unwrap();
    place.does(|work, _| {
        Ok(format!(
            "{} {}",
            work.join("late.txt").exists(),
            work.join(".env").exists()
        ))
    });
    let c = place.talk(&id, "look");
    assert_eq!((log(&c)[1], &c["approval"]), ("true false", &json!(null)));
}

#[test]
fn a_discard_drops_everything_and_keeps_the_repository_of_the_copy() {
    let place = Place::new();
    fs::create_dir(place.project().join(".git")).unwrap();
    fs::write(place.project().join(".git/HEAD"), "x").unwrap();
    let id = place.conversation("~/project");
    place.writes("b.txt", "b", "ok");
    let c = place.talk(&id, "go");
    assert!(c["approval"]["open"].as_bool().unwrap());
    let c = place.act(&id, "discard", &json!({}));
    assert_eq!(
        (&c["approval"], log(&c).last()),
        (&json!(null), Some(&"Its changes are gone."))
    );
    assert!(
        place.copy(&id, "work").join(".git/HEAD").exists()
            && !place.copy(&id, "work").join("b.txt").exists()
    );
}

#[test]
fn what_was_just_dropped_comes_back_until_something_is_said() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.does(|work, _| {
        fs::write(work.join("b.txt"), "b").unwrap();
        fs::remove_file(work.join("a.txt")).unwrap();
        Ok("ok".into())
    });
    let waited = place.talk(&id, "go")["approval"]["count"].clone();
    let dropped = place.act(&id, "discard", &json!({}));
    let offer =
        |c: &serde_json::Value| c["messages"].as_array().unwrap().last().unwrap()["offers"].clone();
    assert_eq!(offer(&dropped)[0]["kind"], "restore");
    let back = place.act(&id, "restore", &json!({}));
    assert_eq!((&back["approval"]["count"], waited), (&json!(2), json!(2)));
    assert_ne!(log(&back).last(), Some(&"Its changes are gone."));
    assert_eq!(
        fs::read_to_string(place.copy(&id, "work").join("b.txt")).unwrap(),
        "b"
    );
    assert!(!place.copy(&id, "work").join("a.txt").exists());
    let again = format!("/api/conversations/{id}/restore");
    assert_eq!(place.post(&again, &json!({})).status, 409, "only once");
    place.act(&id, "discard", &json!({}));
    place.does(|_, _| Ok("ok".into()));
    place.talk(&id, "something else");
    assert_eq!(place.post(&again, &json!({})).status, 409);
}

#[test]
fn a_file_another_session_changed_meanwhile_names_it() {
    let place = Place::new();
    let (first, second) = (
        place.conversation("~/project"),
        place.conversation("~/project"),
    );
    for (id, text) in [(&first, "first\n"), (&second, "second\n")] {
        place.writes("a.txt", text, "ok");
        place.talk(id, &format!("make it {}", text.trim()));
    }
    place.act(&first, "accept", &json!({}));
    let said = place.act(&second, "accept", &json!({}))["said"].clone();
    let title = place.show(&first)["title"].clone();
    assert_eq!(
        said,
        format!(
            "Nothing was put in ~/project. Not replaced, because the session “{}” changed it meanwhile: a.txt.",
            title.as_str().unwrap()
        )
    );
    fs::write(place.project().join("a.txt"), "mine\n").unwrap();
    let said = place.act(&second, "accept", &json!({}))["said"].clone();
    assert!(said.as_str().unwrap().contains("because you changed it"));
}

#[test]
fn a_file_shows_its_changes_only_while_it_waits() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.writes("a.txt", "two\n", "ok");
    place.talk(&id, "go");
    let diff = place.get(&format!("/api/conversations/{id}/diff?path=a.txt"));
    assert!(
        diff.body["diff"]
            .as_str()
            .unwrap()
            .ends_with("-one\n+two\n")
    );
    assert_eq!(
        place
            .get(&format!("/api/conversations/{id}/diff?path=../state.json"))
            .status,
        404
    );
}

/// Opens `a.txt`: the lines that changed, and from when on they are shown.
fn opened(place: &Place, id: &str, since: &str) -> (String, Option<String>) {
    let read = place.get(&format!("/api/conversations/{id}/diff?path=a.txt{since}"));
    let lines = read.body["diff"].as_str().unwrap().lines().skip(3);
    let picks = read.body["since"].as_array().unwrap();
    let on = picks.iter().find(|pick| pick["on"] == true);
    (
        lines.collect::<Vec<_>>().join(" "),
        on.map(|pick| pick["value"].as_str().unwrap().into()),
    )
}

/// Where the user stands with the first file that waits.
fn seen(place: &Place, id: &str) -> serde_json::Value {
    place.show(id)["approval"]["tree"][0]["seen"].clone()
}

#[test]
fn only_what_is_new_is_to_be_read_again() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.writes("a.txt", "one\n2\n", "ok");
    let before = place.talk(&id, "go")["updated"].clone();
    assert_eq!(seen(&place, &id), json!(null));
    assert_eq!(opened(&place, &id, ""), (" one +2".into(), None));
    assert_eq!(seen(&place, &id), "read");
    assert_eq!(place.show(&id)["updated"], before, "reading is no news");
    place.writes("a.txt", "one\n2\n3\n", "ok");
    place.talk(&id, "more");
    assert_eq!(seen(&place, &id), "changed");
    for _ in 0..2 {
        let new = (" one  2 +3".into(), Some("reading".into()));
        assert_eq!(opened(&place, &id, ""), new, "read twice, it says the same");
    }
    assert_eq!(seen(&place, &id), "read");
    let all = (" one +2 +3".into(), Some("start".into()));
    assert_eq!(opened(&place, &id, "&since=start"), all);
    place.act(&id, "discard", &json!({}));
    place.writes("a.txt", "one\n4\n", "ok");
    place.talk(&id, "again");
    assert_eq!(seen(&place, &id), json!(null));
    assert_eq!(opened(&place, &id, ""), (" one +4".into(), None));
}

#[test]
fn the_last_request_is_shown_alone() {
    let place = Place::new();
    let id = place.conversation("~/project");
    for text in ["one\n2\n", "one\n2\n3\n"] {
        place.writes("a.txt", text, "ok");
        place.talk(&id, "go");
    }
    let all = (" one +2 +3".into(), Some("start".into()));
    assert_eq!(opened(&place, &id, ""), all, "never read: all of it");
    let last = (" one  2 +3".into(), Some("request".into()));
    assert_eq!(opened(&place, &id, "&since=request"), last);
    let wrong = place.get(&format!(
        "/api/conversations/{id}/diff?path=a.txt&since=ever"
    ));
    assert_eq!(wrong.status, 400);
}

#[test]
fn other_sites_and_bad_requests_are_refused() {
    let place = Place::new();
    let json = ("Content-Type", "application/json");
    let post = |headers: &[_], body: &str| {
        place
            .request("POST", "/api/conversations", headers, Some(body.into()))
            .status
    };
    assert_eq!(post(&[json], "{}"), 201);
    assert_eq!(post(&[json, ("Origin", "https://evil.example")], "{}"), 403);
    assert_eq!(post(&[json, ("Host", "evil.example")], "{}"), 403);
    assert_eq!(post(&[("Content-Type", "text/plain")], "{}"), 415);
    assert_eq!(post(&[json], "{"), 400);
    assert_eq!(
        post(
            &[json],
            &format!(r#"{{"source": "{}"}}"#, "x".repeat(1024 * 1024))
        ),
        413
    );
    assert_eq!(post(&[json], r#"{"source": "/etc"}"#), 400);
    assert_eq!(place.get("/api/conversations/c_00000000").status, 404);
    assert_eq!(place.get("/api/nope").status, 404);
    assert_eq!(
        place.get("/api/folders?path=~/pro").body["folders"][0]["path"],
        "~/project"
    );
    assert_eq!(place.get("/api/status").body["model"], "script");
    assert!(place.get("/api/profile").body["timings"].is_array());
}

/// Makes the agent write a file at its next answer, and waits until no file waits.
fn filed(place: &Place, id: &str, path: &'static str) -> serde_json::Value {
    place.writes(path, "new\n", "ok");
    place.act(id, "messages", &json!({ "text": "go" }));
    place.until(id, |c| {
        c["busy"] == false && c["approval"].is_null() && place.project().join(path).exists()
    })
}

/// The choice that is made about the files of a conversation.
fn filing(c: &serde_json::Value) -> Option<&str> {
    let picks = c["filing"].as_array().unwrap();
    let on = picks.iter().find(|pick| pick["on"] == true)?;
    on["value"].as_str()
}

#[test]
fn files_go_alone_in_a_session_once_the_user_said_so() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.writes("b.txt", "b\n", "ok");
    let c = place.talk(&id, "go");
    assert_eq!(
        (filing(&c), &c["approval"]["brief"], &c["approval"]["asks"]),
        (Some("ask"), &json!(true), &json!(true))
    );
    assert_eq!(c["can_always"], true);
    // What waits goes at once, then what comes.
    let c = place.act(&id, "settings", &json!({ "filing": "session" }));
    assert_eq!(
        (filing(&c), c["approval"].is_null()),
        (Some("session"), true)
    );
    assert!(place.project().join("b.txt").exists());
    let c = filed(&place, &id, "c.txt");
    assert_eq!(
        log(&c).last().unwrap(),
        &"1 file put in ~/project, without asking, as you chose for this session."
    );
    let offers =
        |c: &serde_json::Value| c["messages"].as_array().unwrap().last().unwrap()["offers"].clone();
    assert_eq!(offers(&c)[1]["kind"], "ask_first", "after the way to them");
    let c = place.act(&id, "settings", &json!({ "filing": "ask" }));
    assert_eq!(offers(&c), json!([{ "kind": "see", "warning": "" }]));
    // Another session asks.
    assert_eq!(
        filing(&place.show(&place.conversation("~/project"))),
        Some("ask")
    );
    assert_eq!(filing(&place.show(&place.conversation(""))), None);
}

#[test]
fn files_go_alone_in_every_session_of_a_folder_until_the_user_takes_it_back() {
    let place = Place::new();
    let first = place.conversation("~/project");
    place.act(&first, "settings", &json!({ "filing": "always" }));
    let place = place.restart();
    let id = place.conversation("~/project");
    assert_eq!(filing(&filed(&place, &id, "b.txt")), Some("always"));
    place.act(&id, "settings", &json!({ "filing": "ask" }));
    assert_eq!(filing(&place.show(&first)), Some("ask"));
    place.writes("c.txt", "c\n", "ok");
    assert_eq!(place.talk(&id, "go")["approval"]["count"], 1);
}

#[test]
fn a_session_can_start_with_its_files_going_alone() {
    let place = Place::new();
    let picks = |query: &str| {
        let shown = place.get(&format!("/api/filing?{query}"));
        assert_eq!(shown.status, 200, "{query}");
        filing(&json!({ "filing": shown.body })).map(str::to_owned)
    };
    assert_eq!(picks("folder="), None, "nowhere to put them");
    assert_eq!(picks("folder=~/project").as_deref(), Some("ask"));
    let chosen = picks("folder=~/project&chosen=session");
    assert_eq!(chosen.as_deref(), Some("session"));
    for query in [
        "folder=/etc",
        "folder=~/../..",
        "folder=~/project&chosen=all",
    ] {
        let refused = place.get(&format!("/api/filing?{query}"));
        assert_eq!(refused.status, 400, "{query}");
    }
    let make = |body: serde_json::Value| place.post("/api/conversations", &body);
    let hostile = make(json!({ "source": "~/project", "filing": "all" }));
    assert_eq!(hostile.status, 422);
    let made = make(json!({ "source": "~/project", "filing": "session" }));
    assert_eq!(filing(&made.body), Some("session"));
    let id = made.body["id"].as_str().unwrap();
    filed(&place, id, "b.txt");
    // Without a folder there is nothing to choose, and nothing to refuse.
    assert_eq!(make(json!({ "filing": "always" })).status, 201);
    make(json!({ "source": "~/project", "filing": "always" }));
    assert_eq!(picks("folder=~/project").as_deref(), Some("always"));
    // A page cannot say that nobody was asked.
    let path = format!("/api/conversations/{id}/accept");
    assert_eq!(
        place.post(&path, &json!({ "alone": "session" })).status,
        422
    );
}

#[test]
fn a_folder_that_cannot_be_written_in_is_said_in_words_with_what_the_system_said() {
    use std::os::unix::fs::PermissionsExt;
    let place = Place::new();
    let id = place.conversation("~/project");
    place.writes("b.txt", "new\n", "ok");
    place.talk(&id, "go");
    let lock = |mode| {
        fs::set_permissions(place.project(), fs::Permissions::from_mode(mode)).unwrap();
    };
    lock(0o555);
    let refused = place.post(&format!("/api/conversations/{id}/accept"), &json!({}));
    lock(0o755);
    assert_eq!(refused.status, 500);
    assert_eq!(
        refused.body["error"],
        "Nothing was put in your folder: Fennec has no right to do it there."
    );
    let detail = refused.body["detail"].as_str().unwrap();
    assert!(detail.contains("os error 13"), "{detail}");
    assert_eq!(place.show(&id)["approval"]["count"], 1);
}

#[test]
fn what_other_agents_obey_and_what_the_user_changed_still_wait() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.act(&id, "settings", &json!({ "filing": "session" }));
    let project = place.project();
    place.does(move |work, _| {
        for path in ["a.txt", "b.txt", "AGENTS.md"] {
            fs::write(work.join(path), "agent\n").unwrap();
        }
        fs::write(project.join("a.txt"), "mine\n").unwrap();
        Ok("ok".into())
    });
    place.act(&id, "messages", &json!({ "text": "go" }));
    let c = place.until(&id, |c| c["busy"] == false && c["approval"]["count"] == 2);
    assert_eq!(
        log(&c).last().unwrap(),
        &"1 file put in ~/project, without asking, as you chose for this session. 2 files still waiting."
    );
    assert!(place.project().join("b.txt").exists());
    assert!(!place.project().join("AGENTS.md").exists());
    let mine = fs::read_to_string(place.project().join("a.txt")).unwrap();
    assert_eq!(mine, "mine\n");
    let c = place.act(&id, "settings", &json!({ "filing": "ask" }));
    assert_eq!(c["can_always"], false, "it would change nothing for them");
}
