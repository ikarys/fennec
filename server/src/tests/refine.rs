//! A task made ready for an agent: only proposed, and stopped with the page that asked.

use std::fs;
use std::io::Write;
use std::net::TcpStream;
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};

use crate::tests::factory::post;
use crate::tests::models::Swap;
use crate::tests::place::Place;
use crate::tests::settings::{all, set};

/// Writes a task. Gives its id.
fn write(place: &Place) -> String {
    let task = json!({ "project": place.project(), "text": "fix teh cart\nits total" });
    post(place, "tasks", &task)["id"].as_str().unwrap().into()
}

/// The title and the note of a task.
fn words(place: &Place, task: &str) -> (Value, Value) {
    let sheet = place.get(&format!("/api/factory?task={task}")).body["task"].clone();
    (sheet["title"].clone(), sheet["note"].clone())
}

#[test]
fn a_task_is_made_ready_from_a_copy_of_its_project_and_only_proposed() {
    let place = Place::new();
    fs::write(place.project().join("AGENTS.md"), "Test with `just test`.").unwrap();
    fs::write(place.project().join("cart.py"), "total = 1").unwrap();
    let task = write(&place);
    let (seen, sees) = mpsc::channel();
    place.does(move |work, _| {
        // Whatever it does there stays there.
        fs::write(work.join("cart.py"), "broken").unwrap();
        seen.send(work.to_owned()).unwrap();
        Ok(json!({
            "title": "fix the cart",
            "text": "Its total is wrong.",
            "files": [{ "path": "cart.py", "why": "the total" }, { "path": "gone.py", "why": "?" }],
            "done": ["`just test` passes"],
            "questions": [{ "q": "Since when?", "options": ["Today", "Always"] }],
        })
        .to_string())
    });
    let wish = json!({ "wish": "one sentence" });
    let refined = post(&place, &format!("tasks/{task}/refine"), &wish);
    let note = "Its total is wrong.\n\nWhere to look:\n- `cart.py`: the total\n\nIt is finished when:\n- `just test` passes";
    assert_eq!(
        (&refined["title"], &refined["note"]),
        (&json!("Fix the cart"), &json!(note))
    );
    assert_eq!(refined["questions"][0]["options"][1]["label"], "Always");
    let told = &place.prompts()[0];
    for word in ["fix teh cart", "its total", "one sentence", "/work"] {
        assert!(told.contains(word), "{word}: {told}");
    }
    assert_eq!((place.shells(), place.lent()), (vec![false], vec![vec![]]));
    assert_eq!(place.guides(), [Some("Test with `just test`.".into())]);
    let kept = ("fix teh cart".into(), "its total".into());
    assert_eq!(words(&place, &task), kept, "the user did not keep it");
    let file = fs::read_to_string(place.project().join("cart.py")).unwrap();
    assert_eq!(file, "total = 1", "it worked on a copy");
    assert!(!sees.recv().unwrap().exists(), "the copy is gone");
    assert_eq!(place.get("/api/conversations").body["projects"], json!([]));
}

#[test]
fn what_the_user_settles_goes_with_what_they_keep() {
    let place = Place::new();
    let task = write(&place);
    let kept = json!({ "title": "Fix", "note": "It is wrong.", "settled": [{ "q": "Since when?", "answer": "Today" }] });
    post(&place, &format!("tasks/{task}"), &kept);
    assert_eq!(
        words(&place, &task).1,
        "It is wrong.\n\n- Since when? Today"
    );
}

#[test]
fn a_task_without_a_project_reads_nothing() {
    let place = Place::new();
    let task = post(
        &place,
        "tasks",
        &json!({ "project": "", "text": "buy a desk" }),
    );
    place.does(|work, _| {
        assert_eq!(fs::read_dir(work).unwrap().count(), 0);
        Ok(r#"{"title": "Buy a desk", "files": [{"path": "etc", "why": "?"}]}"#.into())
    });
    let id = task["id"].as_str().unwrap();
    let refined = post(&place, &format!("tasks/{id}/refine"), &json!({}));
    assert_eq!(refined["note"], "");
}

#[test]
fn what_cannot_be_refined_says_why() {
    let place = Place::new();
    let task = write(&place);
    let refine = |id: &str| place.post(&format!("/api/factory/tasks/{id}/refine"), &json!({}));
    place.says("I would rather not.");
    place.says(r#"{"note": "no title"}"#);
    for _ in 0..2 {
        let refused = refine(&task);
        assert_eq!(refused.status, 502);
        let why = refused.body["error"].as_str().unwrap();
        assert!(why.starts_with("It could not be refined"), "{why}");
    }
    assert_eq!(refine("t99").status, 409);
    post(
        &place,
        &format!("tasks/{task}/done"),
        &json!({ "on": true }),
    );
    assert_eq!(refine(&task).status, 409);
    assert_eq!(place.prompts().len(), 2, "no model is asked for nothing");
}

#[test]
fn the_user_picks_what_refines_a_task_apart_from_new_sessions() {
    const MODELS: &str = "/api/settings/models";
    let server = Swap::new("qwen");
    let place = Place::with_models(&server.url);
    let task = write(&place);
    let path = format!("/api/factory/tasks/{task}/refine");
    let refine = || {
        place.says(r#"{"title": "Fix"}"#);
        assert_eq!(place.post(&path, &json!({})).status, 200);
        place.minds().pop().unwrap()
    };
    place.post("/api/mind", &json!({ "model": "qwen", "effort": "low" }));
    assert_eq!(refine(), ("qwen".into(), "low".into()), "as new sessions");
    let pick = |change: Value| {
        let mut edit = json!({ "do": "refine" });
        edit.as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        edit
    };
    let view = set(&place, MODELS, &pick(json!({ "model": "glimmer" })));
    assert_eq!(all(&view["refine"]["models"]), ["", "glimmer", "qwen"]);
    // Only a model that was loaded tells its efforts.
    assert_eq!(refine(), ("glimmer".into(), String::new()));
    set(&place, MODELS, &pick(json!({ "effort": "medium" })));
    assert_eq!(refine(), ("glimmer".into(), "medium".into()));
    assert_eq!(
        place.get("/api/mind").body["told"],
        view["start"]["told"],
        "new sessions keep theirs"
    );
    assert_eq!(
        place
            .post(MODELS, &pick(json!({ "model": "invented" })))
            .status,
        409
    );
    set(&place, MODELS, &pick(json!({ "model": "" })));
    assert_eq!(refine().1, "low");
    // One that is gone is never replaced in silence.
    let tiny = |what: &str| json!({ "do": what, "url": server.url, "id": "tiny", "label": "", "tokens": null });
    set(&place, MODELS, &tiny("add_model"));
    set(&place, MODELS, &pick(json!({ "model": "tiny" })));
    set(&place, MODELS, &tiny("drop_model"));
    let refused = place.post(&path, &json!({}));
    assert_eq!(refused.status, 502);
    assert!(
        refused.body["error"]
            .as_str()
            .unwrap()
            .contains("tiny is not there now"),
        "{}",
        refused.body
    );
}

#[test]
fn a_page_that_leaves_stops_the_model() {
    let place = Place::new();
    let task = write(&place);
    let ((begun, begins), (ended, ends)) = (mpsc::channel(), mpsc::channel());
    place.does(move |_, stop| {
        begun.send(()).unwrap();
        ended.send(stop.wait(Duration::from_secs(20))).unwrap();
        Err("stopped".into())
    });
    let mut page = TcpStream::connect(("127.0.0.1", place.port)).unwrap();
    write!(
        page,
        "POST /api/factory/tasks/{task}/refine HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nx-fennec-key: {}\r\n\
         Content-Type: application/json\r\nContent-Length: 2\r\n\r\n{{}}",
        place.port,
        place.key()
    )
    .unwrap();
    begins.recv_timeout(Duration::from_secs(20)).unwrap();
    drop(page);
    assert!(ends.recv_timeout(Duration::from_secs(20)).unwrap());
}
