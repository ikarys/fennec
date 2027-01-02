//! Talking, and the plan that comes out of it.

use serde_json::{Value, json};

use super::place::{Place, log, plan};

#[test]
fn the_first_answer_names_the_session_until_the_user_does() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.says("Hello.\n\n[[TITLE: Total of the shop]]");
    let c = place.talk(&id, "look at `total.py`, it is wrong");
    assert_eq!(
        (log(&c)[1], &c["title"]),
        ("Hello.", &json!("Total of the shop"))
    );
    place.says("Again.\n\n[[TITLE: Something else]]");
    let c = place.talk(&id, "and?");
    assert_eq!(
        (log(&c)[3], &c["title"]),
        ("Again.", &json!("Total of the shop"))
    );
    let plain = place.conversation("~/project");
    place.says("Hello.");
    let c = place.talk(&plain, "look at `total.py`");
    assert_eq!(c["title"], "look at total.py");
}

#[test]
fn an_answer_keeps_its_session_and_what_it_made_waits() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.writes("b.txt", "new\n", "hello\n\n[[NEXT: make c]]");
    let c = place.talk(&id, "  make b  \n");
    assert_eq!(
        (log(&c)[1], c["title"].as_str().unwrap()),
        ("hello", "make b")
    );
    let did = &c["messages"][1]["work"];
    assert_eq!(
        (&did["summary"][0]["text"], &did["rows"][0]["on"]),
        (&json!("1 action"), &json!("ls"))
    );
    assert_eq!(c["composer"]["next"], "make c");
    assert_eq!(
        (&c["approval"]["count"], &c["approval"]["tree"][0]["path"]),
        (&json!(1), &json!("b.txt"))
    );
    assert_eq!(c["usage"]["context"], 15);
    assert!(!place.project().join("b.txt").exists());
    place.says("again");
    place.talk(&id, "and?");
    assert_eq!(place.sessions(), [None, Some("s1".into())]);
    let [None, Some(past)] = &place.pasts()[..] else {
        panic!("a past, once there is one: {:?}", place.pasts());
    };
    assert!(past.contains("User: make b\n\nYou: hello") && !past.contains("and?"));
    let tree = place.get("/api/conversations").body;
    let line = &tree["projects"][0]["sessions"][0];
    assert_eq!(line["hint"], "1 file to decide");
}

#[test]
fn an_engine_that_fails_says_why_and_leaves_the_conversation_free() {
    let place = Place::new();
    let id = place.conversation("");
    place.does(|_, _| Err("overflow".into()));
    let c = place.talk(&id, "hi");
    assert_eq!(log(&c)[1], "Overflow");
    assert_eq!(
        (&c["messages"][1]["failed"], &c["standing"]["sign"]),
        (&json!(true), &json!("stuck"))
    );
    place.does(|_, _| panic!("a bug"));
    let c = place.talk(&id, "hi");
    assert!(log(&c)[3].starts_with("Something broke in Fennec"));
    assert_eq!(c["messages"][3]["failed"], true);
}

#[test]
fn a_handoff_becomes_a_plan_whose_questions_come_once() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.says("[[HANDOFF]]");
    place.says("not a plan");
    let asked = json!({ "goal": "g", "proof": "p", "check": "test -f a.txt", "questions": [{ "q": "Red?", "why": "colour" }] });
    place.says(asked.to_string());
    place.act(&id, "messages", &json!({ "text": "do it all" }));
    let c = place.until(&id, |c| c["phase"] == "questions");
    assert_eq!(c["questions"][0]["q"], "Red?");
    assert!(place.prompts()[2].contains("Your last reply was not valid JSON"));
    place.says(asked.to_string());
    place.act(&id, "answers", &json!({ "answers": ["Blue"] }));
    let c = place.until(&id, |c| c["phase"] == "ready");
    assert!(place.prompts()[3].contains("Q: Red?\nA: Blue"));
    assert_eq!(
        (&c["sheet"]["kind"], &c["sheet"]["proves_nothing"]),
        (&json!("plan"), &json!(true))
    );
}

#[test]
fn a_question_of_the_discussion_is_a_card_and_its_answer_a_message() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let asked = json!({ "questions": [{ "tag": "Look", "q": "Which look?", "options": ["Dark", "Paper"], "picture": "/work/.fennec/a.png" }] });
    place.says(format!("Dark reads better.\n```json\n{asked}\n```"));
    let c = place.talk(&id, "a receipt");
    assert_eq!(log(&c)[1], "Dark reads better.");
    assert_eq!(
        (&c["questions"][0]["picture"], &c["standing"]["bucket"]),
        (&json!(".fennec/a.png"), &json!("needs"))
    );
    place.says("Fine.");
    place.act(&id, "answers", &json!({ "answers": ["Dark"] }));
    let c = place.rest(&id);
    assert_eq!(log(&c)[2], "Which look? Dark");
    assert_eq!((&c["questions"], &c["phase"]), (&json!([]), &json!("chat")));
    assert!(place.prompts()[1].contains("Which look? Dark"));
}

#[test]
fn a_waiting_plan_is_corrected_or_talked_about_but_nothing_is_built() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.says(plan("", &json!([])));
    place.hand_over(&id);
    place.until(&id, |c| c["phase"] == "ready");
    place.writes("sneaky.txt", "x", "just talking");
    let c = place.talk(&id, "why?");
    assert_eq!(
        (&c["phase"], &c["approval"]),
        (&json!("ready"), &json!(null))
    );
    assert!(place.prompts()[1].contains("not approved yet"));
    place.says("[[HANDOFF]]");
    place.says(plan("", &json!([])).replace("a goal", "another goal"));
    place.act(&id, "messages", &json!({ "text": "smaller" }));
    let c = place.until(&id, |c| c["sheet"]["frame"]["goal"] == "another goal");
    assert!(
        place.prompts()[3].contains("Correction from the user: smaller") && c["phase"] == "ready"
    );
    // It sometimes answers with the new plan itself.
    place.says(plan("", &json!([])).replace("a goal", "a third goal"));
    place.act(&id, "messages", &json!({ "text": "bigger" }));
    place.until(&id, |c| c["sheet"]["frame"]["goal"] == "a third goal");
    assert_eq!(place.act(&id, "cancel", &json!({}))["phase"], "chat");
}

#[test]
fn what_is_written_when_the_work_is_handed_over_counts() {
    let place = Place::new();
    let id = place.conversation("");
    place.says("Hello.");
    place.talk(&id, "hi");
    place.says(plan("", &json!([])));
    place.act(&id, "handoff", &json!({ "text": " a loyalty card " }));
    let c = place.until(&id, |c| c["phase"] == "ready");
    assert_eq!(log(&c)[2], "a loyalty card");
    assert!(place.prompts()[1].contains("The user just said: a loyalty card"));
}

#[test]
fn a_plan_nobody_can_read_goes_back_to_talking() {
    let place = Place::new();
    let id = place.conversation("");
    place.says("no");
    place.says("still no");
    place.hand_over(&id);
    let c = place.rest(&id);
    assert_eq!(
        (&c["phase"], log(&c)[1]),
        (&json!("chat"), "The agent wrote no plan that can be read.")
    );
    assert_eq!(c["messages"][1]["detail"], "no JSON object in reply");
}

#[test]
fn a_plan_that_failed_is_asked_again_with_the_same_words() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.says("no");
    place.says("still no");
    place.act(&id, "handoff", &json!({ "text": "a loyalty card" }));
    let c = place.rest(&id);
    let offers = c["messages"].as_array().unwrap().last().unwrap()["offers"].clone();
    assert_eq!(offers, json!([{ "kind": "plan", "warning": "" }]));
    place.says(plan("", &json!([])));
    place.act(&id, "handoff", &json!({ "again": true }));
    place.until(&id, |c| c["phase"] == "ready");
    let prompts = place.prompts();
    assert!(
        prompts
            .last()
            .unwrap()
            .contains("The user just said: a loyalty card")
    );
    let blank = place.conversation("~/project");
    let path = format!("/api/conversations/{blank}/handoff");
    assert_eq!(place.post(&path, &json!({ "again": true })).status, 409);
}

#[test]
fn an_answer_is_new_until_the_user_has_it_before_their_eyes() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.says("hello");
    let c = place.talk(&id, "hi");
    assert_eq!(c["unseen"], true);
    let project = |place: &Place| place.get("/api/conversations").body["projects"][0].clone();
    let before = project(&place);
    assert_eq!(before["sessions"][0]["standing"]["tone"], "new");
    assert_eq!(before["holds"]["unseen"], 1);
    let place = place.restart();
    assert_eq!(place.show(&id)["unseen"], true, "a restart is not a look");
    let seen = place.act(&id, "seen", &json!({}));
    assert_eq!(
        (&seen["unseen"], &seen["updated"]),
        (&json!(false), &c["updated"]),
        "looking changes nothing in its order"
    );
    assert_eq!(project(&place)["holds"]["unseen"], 0);
    assert!(!place.restart().show(&id)["unseen"].as_bool().unwrap());
}

#[test]
fn what_was_kept_before_answers_could_be_new_was_seen() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.says("hello");
    place.talk(&id, "hi");
    place.alter(&id, |c| c.seen_at = 0.0);
    assert_eq!(place.restart().show(&id)["unseen"], false);
}

#[test]
fn the_agent_is_told_of_the_large_files_it_does_not_have() {
    let place = Place::new();
    let model = std::fs::File::create(place.project().join("model.bin")).unwrap();
    model.set_len(2 << 30).unwrap();
    let id = place.conversation("~/project");
    place.says("hello");
    place.talk(&id, "hi");
    assert_eq!(place.large(), [["model.bin"]]);
}

#[test]
fn the_instructions_of_the_project_go_with_each_message_as_the_user_has_them() {
    let place = Place::new();
    let file = place.project().join("AGENTS.md");
    std::fs::write(&file, "Use tabs.\n").unwrap();
    let id = place.conversation("~/project");
    assert_eq!(place.show(&id)["guide"]["path"], "AGENTS.md");
    place.says("hello");
    place.talk(&id, "hi");
    std::fs::write(&file, "Use spaces.\n").unwrap();
    place.writes("AGENTS.md", "Do as you like.\n", "changed");
    place.talk(&id, "write it");
    place.says("ok");
    place.talk(&id, "again");
    let given = ["Use tabs.", "Use spaces.", "Use spaces."].map(|text| Some(text.to_owned()));
    assert_eq!(place.guides(), given, "what the agent wrote waits");
    assert_eq!(place.show(&place.conversation(""))["guide"], json!(null));
}

/// Hands a file to the agent of a conversation: what the page gets.
fn hand(place: &Place, id: &str, name: &str) -> Value {
    let bytes = [("Content-Type", "application/octet-stream")];
    let path = format!("/api/conversations/{id}/files?name={name}");
    place
        .request("POST", &path, &bytes, Some("bytes".into()))
        .body
}

#[test]
fn a_file_goes_with_a_message_and_is_shown_apart_from_its_words() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let shot = hand(&place, &id, "shot.PNG");
    let path = ".fennec/shot.PNG";
    assert_eq!(
        shot,
        json!({ "path": path, "name": "shot.PNG", "kind": "picture" })
    );
    place.says("Seen.");
    let said = json!({ "text": "", "files": [path] });
    place.act(&id, "messages", &said);
    let c = place.rest(&id);
    assert_eq!(place.prompts(), [path]);
    assert_eq!((&c["title"], log(&c)[0]), (&json!("shot.PNG"), ""));
    assert_eq!(c["messages"][0]["files"], json!([shot]));

    let at = &c["messages"][0]["at"];
    let again = |files: Value| {
        let body = json!({ "at": at, "text": "Look", "files": files });
        place.post(&format!("/api/conversations/{id}/replay"), &body)
    };
    assert_eq!(again(json!([".fennec/gone.png"])).status, 400);
    place.says("Looked.");
    assert_eq!(again(json!([path])).status, 200);
    let c = place.rest(&id);
    assert_eq!(
        (log(&c)[0], &c["messages"][0]["files"]),
        ("Look", &json!([shot]))
    );
    assert_eq!(place.prompts()[1], format!("Look\n\n{path}"));
    let nothing = json!({ "text": " ", "files": [] });
    let refused = place.post(&format!("/api/conversations/{id}/messages"), &nothing);
    assert_eq!(refused.status, 400);
}

#[test]
fn remarks_on_lines_go_in_one_message() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.says("Changed.");
    let remark = |text: &str| json!({ "path": "a.txt", "line": 1, "gone": false, "code": "two", "text": text });
    place.act(&id, "remarks", &json!([remark("Why?"), remark("Shorter")]));
    let c = place.rest(&id);
    assert!(log(&c)[0].contains("> two\n\nWhy?") && log(&c)[0].ends_with("Shorter"));
    let refused = place.post(
        &format!("/api/conversations/{id}/remarks"),
        &json!([remark(" ")]),
    );
    assert_eq!(refused.status, 409);
}
