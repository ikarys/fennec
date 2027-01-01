//! Works done alone, from the approval to the page the user comes back to.

use std::fs;
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};

use super::place::{Place, done, log, plan};
use super::waiting::step;

/// Has a plan written, writes the rest of the script, then approves. Returns the plan's page.
fn approve(place: &Place, id: &str, plan: String, script: impl FnOnce(&Place)) -> Value {
    place.says(plan);
    place.hand_over(id);
    let c = place.until(id, |c| c["phase"] == "ready");
    script(place);
    place.act(id, "start", &json!({}));
    c
}

/// The report on the page.
fn report(c: &Value) -> &Value {
    &c["sheet"]["report"]
}

#[test]
fn a_work_is_proved_by_its_command_and_says_what_was_lost() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let c = approve(
        &place,
        &id,
        plan("grep -q two a.txt", &json!([])),
        |place| {
            let notes =
                r#", "choices": ["a choice"], "unchecked": ["a page"], "next": "add three"}"#;
            place.writes("a.txt", "two\n", done("changed").replace('}', notes));
            place.says(r#"{"removed": ["the first line"]}"#);
        },
    );
    assert_eq!(c["sheet"]["proves_nothing"], false);
    let c = place.until(&id, |c| c["phase"] == "done");
    assert_eq!(report(&c)["proof"][0]["trust"], "verified");
    assert_eq!(c["composer"]["next"], "add three");
    assert_eq!(
        (&report(&c)["removed"][0], &report(&c)["choices"][0]),
        (&json!("the first line"), &json!("a choice"))
    );
    assert!(
        report(&c)["evidence"]
            .as_str()
            .unwrap()
            .starts_with("$ grep")
    );
    assert!(place.prompts()[2].contains("-one\n+two"));
    assert_eq!(
        fs::read_to_string(place.project().join("a.txt")).unwrap(),
        "one\n"
    );
}

#[test]
fn tasks_follow_their_order_and_the_list_can_change() {
    let place = Place::new();
    let id = place.conversation("");
    let changes = r#", "list_changes": {"add": [{"title": "three", "proof": "p", "check": "true", "why": "needed"}], "drop": [{"id": "x", "why": "useless"}]}}"#;
    let tasks = json!([
        { "id": "b", "title": "two", "proof": "p", "check": "true", "after": ["a"] },
        { "id": "a", "title": "one", "proof": "p", "check": "true" },
        { "id": "x", "title": "never", "proof": "p", "check": "true", "after": ["b"] },
    ]);
    approve(&place, &id, plan("true", &tasks), |place| {
        place.says(done("did one").replace('}', changes));
        place.says(done("did two"));
        place.says(done("did three"));
        place.says(r#"{"missing": "", "settled": [], "choices": []}"#);
    });
    let c = place.until(&id, |c| c["phase"] == "done");
    assert_eq!(
        report(&c)["done"],
        json!(["did two", "did one", "did three"])
    );
    assert_eq!(
        report(&c)["list_changes"],
        json!(["added t4: needed", "dropped x: useless"])
    );
    let titles: Vec<bool> = ["one", "two", "three"]
        .iter()
        .zip(&place.prompts()[1..])
        .map(|(t, p)| p.contains(&format!("do this: {t}\n")))
        .collect();
    assert_eq!(titles, [true; 3]);
}

#[test]
fn a_question_stops_the_work_and_its_answer_sends_it_back() {
    let place = Place::new();
    let id = place.conversation("");
    approve(&place, &id, plan("true", &json!([])), |place| {
        place.says(
            r#"{"status": "blocked", "question": "Red or blue?", "picture": "/work/.fennec/two.png",
            "options": [{"label": "Red", "why": "warm"}, "", "Blue"]}"#,
        );
    });
    let c = place.until(&id, |c| c["phase"] == "blocked");
    assert_eq!(
        (&report(&c)["heading"], &report(&c)["options"]),
        (
            &json!("Red or blue?"),
            &json!([{ "label": "Red", "why": "warm" }, { "label": "Blue", "why": "" }])
        )
    );
    assert_eq!(report(&c)["picture"], ".fennec/two.png");
    place.says(done("blue it is"));
    place.act(&id, "messages", &json!({ "text": "Blue" }));
    place.until(&id, |c| c["phase"] == "done");
    assert!(place.prompts()[2].contains("You asked: Red or blue?\nThe user says: Blue"));
}

#[test]
fn three_failures_are_off_track_and_only_a_true_verdict_counts() {
    let place = Place::new();
    let id = place.conversation("");
    approve(&place, &id, plan("", &json!([])), |place| {
        for verdict in [
            r#"{"ok": "true", "why": "a text"}"#,
            r#"{"ok": false, "why": "wrong"}"#,
            "nothing",
        ] {
            place.says(done("mine"));
            place.says(verdict);
        }
    });
    let c = place.until(&id, |c| c["phase"] == "off_track");
    assert_eq!(
        report(&c)["evidence"],
        "Proof failed: no JSON object in reply"
    );
    assert!(place.prompts()[3].contains("Proof failed: a text"));
    assert_eq!(report(&c)["went_wrong"], true);
    place.says(done("fixed"));
    place.says(r#"{"ok": true, "why": "seen"}"#);
    place.act(&id, "messages", &json!({ "text": "do it so" }));
    let c = place.until(&id, |c| c["phase"] == "done");
    assert_eq!(
        (&report(&c)["proof"][0]["trust"], &report(&c)["evidence"]),
        (&json!("judged"), &json!("seen"))
    );
}

#[test]
fn a_note_left_at_the_end_is_done_before_it_finishes() {
    let place = Place::new();
    let id = place.conversation("");
    let (go, wait) = mpsc::channel::<()>();
    approve(&place, &id, plan("true", &json!([])), |place| {
        place.does(move |_, _| {
            wait.recv_timeout(Duration::from_secs(10))
                .map(|()| done("first"))
                .map_err(|error| error.to_string())
        });
        place.says(done("second"));
    });
    place.until(&id, |c| c["phase"] == "working");
    let c = place.act(&id, "messages", &json!({ "text": "also blue" }));
    assert_eq!(
        c["composer"]["leave"],
        "Noted. It will read it after this step, or do it before it finishes."
    );
    go.send(()).unwrap();
    let c = place.until(&id, |c| c["phase"] == "done");
    assert!(place.prompts()[2].contains("Notes from the user:\nalso blue"));
    assert_eq!(report(&c)["done"], json!(["second"]));
}

#[test]
fn a_note_is_read_between_two_steps_and_what_was_done_stays_under_its_task() {
    let place = Place::new();
    let id = place.conversation("");
    let (go, wait) = mpsc::channel::<()>();
    let (judge, look) = mpsc::channel::<()>();
    let (tell, told) = mpsc::channel::<Option<String>>();
    let tell_too = tell.clone();
    let tasks = json!([
        { "id": "a", "title": "one", "proof": "p", "check": "" },
        { "id": "b", "title": "two", "proof": "p", "check": "true" },
    ]);
    approve(&place, &id, plan("true", &tasks), |place| {
        place.tells(move |_, hear, _| {
            wait.recv().unwrap();
            for name in ["read a", "read b"] {
                tell.send(step(hear, name)).unwrap();
            }
            Ok(done("did one"))
        });
        place.tells(move |_, hear, _| {
            look.recv().unwrap();
            tell_too.send(step(hear, "read c")).unwrap();
            Ok(r#"{"ok": true, "why": "seen"}"#.into())
        });
        place.says(done("did two"));
        place.says(r#"{"missing": "", "settled": [], "choices": []}"#);
    });
    place.until(&id, |c| c["phase"] == "working");
    let c = place.act(&id, "messages", &json!({ "text": "in blue" }));
    assert_eq!(
        c["composer"]["leave"],
        "Noted. It will read it after this step, or with the next task."
    );
    go.send(()).unwrap();
    assert!(told.recv().unwrap().unwrap().contains("in blue"));
    assert_eq!(told.recv().unwrap(), None, "it is read once");
    place.act(&id, "messages", &json!({ "text": "and big" }));
    judge.send(()).unwrap();
    assert_eq!(told.recv().unwrap(), None, "who judges reads no note");
    let c = place.until(&id, |c| c["phase"] == "done");
    let next = &place.prompts()[3];
    assert!(next.contains("Notes from the user:\nand big\n"), "{next}");
    let notes: Vec<&Value> = c["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| &m["note"])
        .collect();
    assert!(notes.contains(&&json!("read while it worked")));
    let rows = &c["sheet"]["progress"]["tasks"][0]["work"]["rows"];
    let on = |at: usize| rows[at]["on"].as_str().unwrap();
    assert_eq!(
        (on(1), on(2), rows.as_array().unwrap().len()),
        ("a", "b", 3)
    );
    let detail = format!("/api/conversations/{id}/steps/{}", rows[2]["id"]);
    assert_eq!(place.get(&detail).body["text"], "read b");
}

#[test]
fn a_stop_ends_the_work_and_one_in_line_goes_back_to_its_plan() {
    let place = Place::new();
    let (first, second) = (place.conversation(""), place.conversation(""));
    for id in [&first, &second] {
        place.says(plan("true", &json!([])));
        place.hand_over(id);
        place.until(id, |c| c["phase"] == "ready");
    }
    place.does(|_, stop| {
        stop.wait(Duration::from_secs(20));
        Err("cut".into())
    });
    place.act(&first, "start", &json!({}));
    place.until(&first, |c| c["phase"] == "working");
    assert_eq!(place.act(&second, "start", &json!({}))["phase"], "queued");
    assert_eq!(place.act(&second, "stop", &json!({}))["phase"], "ready");
    place.act(&first, "stop", &json!({}));
    let c = place.rest(&first);
    assert_eq!((&c["phase"], log(&c)[2]), (&json!("chat"), "Stopped."));
    let refused = place.post(&format!("/api/conversations/{first}/start"), &json!({}));
    assert_eq!(refused.status, 409);
}

#[test]
fn a_model_that_leaves_is_waited_for() {
    let place = Place::new();
    let id = place.conversation("");
    place.model_answers(false);
    place.act(&id, "messages", &json!({ "text": "hi" }));
    place.until(&id, |c| {
        c["activity"]["raw"]
            .as_str()
            .is_some_and(|text| text.starts_with("Model unreachable"))
    });
    place.act(&id, "stop", &json!({}));
    assert_eq!(log(&place.rest(&id))[1], "Stopped.");
    assert!(place.prompts().is_empty());
}

#[test]
fn several_tasks_get_a_last_reader() {
    let place = Place::new();
    let id = place.conversation("");
    let task = |id: &str| json!({ "id": id, "title": id, "proof": "p", "check": "true" });
    approve(
        &place,
        &id,
        plan("true", &json!([task("a"), task("b")])),
        |place| {
            place.says(r#"{"status": "done", "summary": "a", "unchecked": ["the page", "the size"], "choices": ["one", "two"]}"#);
            place.says(done("b"));
            place.says(r#"{"missing": "no title", "settled": [1], "choices": [2, 9]}"#);
        },
    );
    let c = place.until(&id, |c| c["phase"] == "done");
    assert_eq!(report(&c)["choices"], json!(["two"]));
    let unchecked: Vec<&Value> = report(&c)["proof"].as_array().unwrap()[1..]
        .iter()
        .map(|line| &line["text"])
        .collect();
    assert_eq!(unchecked, ["no title", "the size"]);
}

#[test]
fn a_note_in_a_hurry_cuts_the_step_which_starts_again_with_it() {
    let place = Place::new();
    let id = place.conversation("");
    let task = |id: &str| json!({ "id": id, "title": id, "proof": "p", "check": "true" });
    let tasks = json!([task("a"), task("b")]);
    let hurry = format!("/api/conversations/{id}/hurry");
    approve(&place, &id, plan("true", &tasks), |place| {
        // More cuts than the attempts a task has: none of them counts.
        for _ in 0..4 {
            place.does(|_, stop| {
                stop.wait(Duration::from_secs(20));
                Err("cut".into())
            });
        }
        place.says(done("a"));
        place.says(done("b"));
        place.says("{}");
    });
    for (at, note) in ["one", "two", "three", "four"].into_iter().enumerate() {
        // Its step has to run: before, the note would only go with it.
        place.until(&id, |_| place.prompts().len() == at + 2);
        assert_eq!(place.post(&hurry, &json!({})).status, 409, "nothing waits");
        let c = place.act(&id, "messages", &json!({ "text": note }));
        assert_eq!(c["composer"]["can_hurry"], true);
        place.act(&id, "hurry", &json!({}));
    }
    let c = place.until(&id, |c| c["phase"] == "done");
    assert!(!log(&c).contains(&"Stopped."));
    let prompts = place.prompts();
    assert!(prompts[2].contains("one") && prompts[2].contains("You were stopped in the middle"));
    assert!(prompts[5].contains("one\ntwo\nthree\nfour"), "none is lost");
    assert!(
        !prompts[6].contains("Notes from the user") && !prompts[6].contains("You were stopped")
    );
}

#[test]
fn a_stop_wins_over_a_note_in_a_hurry() {
    let place = Place::new();
    let id = place.conversation("");
    let (go, wait) = std::sync::mpsc::channel::<()>();
    approve(&place, &id, plan("true", &json!([])), |place| {
        place.does(move |_, _| {
            wait.recv().unwrap();
            Err("cut".into())
        });
    });
    place.until(&id, |_| place.prompts().len() == 2);
    place.act(&id, "messages", &json!({ "text": "in blue" }));
    place.act(&id, "hurry", &json!({}));
    place.act(&id, "stop", &json!({}));
    go.send(()).unwrap();
    let c = place.rest(&id);
    assert_eq!((&c["phase"], place.prompts().len()), (&json!("chat"), 2));
}

/// A finished work that made `a.txt` say "two", proved by a command.
fn finished(place: &Place) -> String {
    let id = place.conversation("~/project");
    approve(place, &id, plan("grep -q two a.txt", &json!([])), |place| {
        place.writes("a.txt", "two\n", done("changed"));
        place.says(r#"{"removed": []}"#);
    });
    place.until(&id, |c| c["phase"] == "done");
    id
}

#[test]
fn a_correction_of_a_finished_work_is_proved_again_and_told_in_its_report() {
    let place = Place::new();
    let id = finished(&place);
    let object = r#"{"status": "done", "summary": "two, then three", "unchecked": ["a screen"]}"#;
    place.writes("a.txt", "two\nthree\n", object);
    place.says(r#"{"removed": ["the first line"]}"#);
    let c = place.talk(&id, "add three");
    assert!(place.prompts()[3].starts_with("add three\n\n(From the tool"));
    assert_eq!(
        log(&c)[log(&c).len() - 2..],
        [
            "two, then three",
            "Checked again after this correction: the proof holds."
        ]
    );
    assert_eq!(c["phase"], "done");
    assert_eq!(report(&c)["done"], json!(["two, then three"]));
    assert_eq!(report(&c)["removed"], json!(["the first line"]));
    assert_eq!(report(&c)["proof"][0]["trust"], "verified");
    // A question changes no file: there is nothing to check.
    place.says("Because you asked.");
    let c = place.talk(&id, "why?");
    assert_eq!(log(&c).last(), Some(&"Because you asked."));
    assert_eq!(place.prompts().len(), 6);
}

#[test]
fn a_correction_that_breaks_the_proof_is_not_called_proved() {
    let place = Place::new();
    let id = finished(&place);
    place.writes("a.txt", "four\n", done("four"));
    let c = place.talk(&id, "say four");
    assert_eq!(
        (&c["phase"], &c["busy"]),
        (&json!("off_track"), &json!(false))
    );
    assert_eq!(report(&c)["went_wrong"], true);
    assert_eq!(report(&c)["proof"][0]["trust"], "failed");
    // What they say next sends it back to work, to be proved.
    place.writes("a.txt", "two\n", done("two again"));
    place.says(r#"{"removed": []}"#);
    place.act(&id, "messages", &json!({ "text": "put two back" }));
    let c = place.until(&id, |c| c["phase"] == "done");
    assert_eq!(report(&c)["proof"][0]["trust"], "verified");
}

#[test]
fn a_correction_cut_by_an_error_leaves_nothing_proved() {
    let place = Place::new();
    let id = finished(&place);
    place.does(|work, _| {
        fs::write(work.join("a.txt"), "half\n").unwrap();
        Err("the engine broke".into())
    });
    let c = place.talk(&id, "say half");
    assert_eq!(c["phase"], "off_track");
    assert!(
        report(&c)["evidence"]
            .as_str()
            .unwrap()
            .contains("not checked again")
    );
}
