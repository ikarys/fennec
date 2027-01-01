//! The servers the user starts from the folder of a project.

use std::fs;
use std::net::TcpStream;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::time::Duration;

use fennec_engine::protocol::Report;
use serde_json::{Value, json};
use tungstenite::Message;

use super::machine::{asked, open_at, read, say, shows, talk};
use super::place::Place;

/// A server that says where it listens, on a port that is free.
const SITE: &str = "exec python3 -u -m http.server 0 --bind 127.0.0.1";

/// Does something with a server of the project of a session.
fn order(place: &Place, id: &str, order: &Value) -> (u16, Value) {
    let answer = place.post(&format!("/api/conversations/{id}/servers"), order);
    (answer.status, answer.body)
}

/// Adds a server to the project of a session, and starts it. Gives its number.
fn starts(place: &Place, id: &str, command: &str) -> u64 {
    let new = json!({ "do": "write", "name": "site", "command": command, "start": true });
    let (status, c) = order(place, id, &new);
    assert_eq!(status, 200, "{c}");
    c["servers"]["list"].as_array().unwrap().last().unwrap()["id"]
        .as_u64()
        .unwrap()
}

/// Waits until the first server of a project is so, and gives it.
fn until(place: &Place, id: &str, wanted: impl Fn(&Value) -> bool) -> Value {
    place.until(id, |c| wanted(&c["servers"]["list"][0]))["servers"]["list"][0].clone()
}

/// Whether something answers at an address.
fn answers(address: &str) -> bool {
    let host = address.trim_start_matches("http://").trim_end_matches('/');
    TcpStream::connect(host).is_ok()
}

#[test]
fn a_server_runs_from_the_folder_for_all_the_sessions_of_its_project_until_it_is_stopped() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let server = starts(&place, &id, SITE);
    let on = until(&place, &id, |one| one["address"] != "");
    assert_eq!(
        (&on["press"], &on["tone"]),
        (&json!("stop"), &json!("running"))
    );
    let address = on["address"].as_str().unwrap();
    assert!(answers(address));
    let other = place.conversation("~/project");
    assert_eq!(place.show(&other)["servers"]["list"][0]["address"], address);
    assert_eq!(place.show(&place.conversation(""))["servers"], json!(null));

    // Again: another one in its place, never two.
    assert_eq!(
        order(&place, &other, &json!({ "do": "start", "id": server })).0,
        200
    );
    assert!(!answers(address));
    let again = until(&place, &id, |one| {
        one["address"] != "" && one["round"] != on["round"]
    });
    let address = again["address"].as_str().unwrap();
    assert!(answers(address));
    order(&place, &id, &json!({ "do": "stop", "id": server }));
    let off = until(&place, &id, |one| one["press"] == "start");
    assert_eq!((&off["note"], &off["address"]), (&json!(""), &json!("")));
    assert!(!answers(address));
}

#[test]
fn all_that_a_server_started_ends_with_it() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let server = starts(&place, &id, "sleep 300 & echo $! > pid; wait");
    let pid = place.project().join("pid");
    let pid = (0..200)
        .find_map(|_| {
            std::thread::sleep(Duration::from_millis(20));
            fs::read_to_string(&pid)
                .ok()
                .filter(|pid| pid.ends_with('\n'))
        })
        .unwrap();
    let process = Path::new("/proc").join(pid.trim());
    assert!(process.exists());
    order(&place, &id, &json!({ "do": "remove", "id": server }));
    assert_eq!(place.show(&id)["servers"]["list"], json!([]));
    let gone = (0..200).any(|_| {
        std::thread::sleep(Duration::from_millis(20));
        !process.exists()
    });
    assert!(gone);
}

#[test]
fn a_server_that_fails_says_so_and_what_it_printed_is_still_there() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let server = starts(&place, &id, "cat a.txt; echo \"port $PORT\"; exit 3");
    let over = until(&place, &id, |one| one["press"] == "start");
    assert_eq!(over["note"], "Failed, exit code 3");
    let at = format!("conversations/{id}/servers/{server}");
    let mut page = open_at(&place, &at, place.key()).unwrap();
    assert!(shows(&mut page, "port").contains("one"));
    assert!(matches!(page.read(), Ok(Message::Close(_))));
    assert_eq!(open_at(&place, &at, "none").unwrap_err(), 401);

    let change = json!({ "do": "write", "id": server, "name": "site", "command": "echo \"port $PORT\"; sleep 60", "port": 4321 });
    assert_eq!(order(&place, &id, &change).0, 200);
    order(&place, &id, &json!({ "do": "start", "id": server }));
    let on = until(&place, &id, |one| one["press"] == "stop");
    assert_eq!(on["address"], "http://localhost:4321");
    shows(&mut open_at(&place, &at, place.key()).unwrap(), "port 4321");
}

#[test]
fn a_server_is_only_reached_from_its_project() {
    let place = Place::new();
    let id = place.conversation("~/project");
    let server = starts(&place, &id, "sleep 60");
    fs::create_dir(place.project().join("sub")).unwrap();
    let other = place.conversation("~/project/sub");
    for what in ["start", "stop", "remove"] {
        assert_eq!(
            order(&place, &other, &json!({ "do": what, "id": server })).0,
            409
        );
    }
    let at = format!("conversations/{other}/servers/{server}");
    assert_eq!(open_at(&place, &at, place.key()).unwrap_err(), 409);
    let none = place.conversation("");
    assert_eq!(
        order(&place, &none, &json!({ "do": "stop", "id": server })).0,
        400
    );
    for (inside, status) in [("..", 409), ("nowhere", 400)] {
        let new = json!({ "do": "write", "name": inside, "command": "ls", "inside": inside, "start": true });
        assert_eq!(order(&place, &id, &new).0, status, "{inside}");
    }
}

#[test]
fn a_project_offers_what_its_files_can_start_and_runs_nothing_to_know_it() {
    let place = Place::new();
    let project = place.project();
    fs::create_dir_all(project.join("web")).unwrap();
    fs::create_dir_all(project.join("node_modules")).unwrap();
    let scripts = r#"{"scripts": {"dev": "vite"}}"#;
    for folder in ["web", "node_modules"] {
        fs::write(project.join(folder).join("package.json"), scripts).unwrap();
    }
    symlink(project.join("web"), project.join("linked")).unwrap();
    fs::write(project.join("justfile"), "x := `touch ran`\ndev:\n  ls\n").unwrap();
    let id = place.conversation("~/project");
    let offers = || place.get(&format!("/api/conversations/{id}/servers")).body["offers"].clone();
    let commands = |offers: Value| -> Vec<String> {
        let all = offers.as_array().unwrap().iter();
        all.map(|one| {
            format!(
                "{} {}",
                one["inside"].as_str().unwrap(),
                one["command"].as_str().unwrap()
            )
        })
        .collect()
    };
    assert_eq!(commands(offers()), [" just dev", "web npm run dev"]);
    let new = json!({ "do": "write", "name": "web", "command": "npm run dev", "inside": "web" });
    order(&place, &id, &new);
    assert_eq!(commands(offers()), [" just dev"]);
    assert!(!project.join("ran").exists());
}

/// The agent asks for a server in its next turn, and answers what it read.
fn will_ask(place: &Place, command: &'static str) {
    place.tells(move |_, hear, _| {
        let args = json!({ "command": command, "why": "to see it", "server": "site" });
        let read = hear(Report::Call {
            tool: "run_on_machine".into(),
            args: args.as_object().unwrap().clone(),
        });
        Ok(json!({ "read": [read] }).to_string())
    });
}

#[test]
fn an_agent_offers_a_server_that_only_starts_with_a_word_of_the_user_each_time() {
    let place = Place::new();
    let id = place.conversation("~/project");
    will_ask(&place, SITE);
    talk(&place, &id);
    let errand = asked(&place, &id);
    assert_eq!(
        (&errand["server"], &errand["command"]),
        (&json!("site"), &json!(SITE))
    );
    assert_eq!(
        (&errand["repeats"], &errand["fences"]),
        (&json!(false), &json!(false))
    );
    assert_eq!(place.show(&id)["servers"]["list"], json!([]));
    for word in ["session", "fence", "terminal"] {
        assert_eq!(say(&place, &id, &errand, word).0, 400, "{word}");
    }
    assert_eq!(say(&place, &id, &errand, "run").0, 200);
    let told = read(&place, &id)[0]["text"].as_str().unwrap().to_owned();
    let server = place.show(&id)["servers"]["list"][0].clone();
    let address = server["address"].as_str().unwrap();
    assert!(
        told.contains("Serving HTTP") && told.ends_with(&format!("[it runs at {address}]")),
        "{told}"
    );

    // Without asking for what has no risk, a server is still asked. The same name is the same server.
    place.act(&id, "settings", &json!({ "leave": "fenced" }));
    will_ask(&place, "exit 4");
    talk(&place, &id);
    assert_eq!(say(&place, &id, &asked(&place, &id), "run").0, 200);
    assert_eq!(read(&place, &id)[0]["exit"], 4);
    let list = place.show(&id)["servers"]["list"].clone();
    assert_eq!(
        (list.as_array().unwrap().len(), &list[0]["id"]),
        (1, &server["id"])
    );

    will_ask(&place, "touch no");
    talk(&place, &id);
    assert_eq!(say(&place, &id, &asked(&place, &id), "refuse").0, 200);
    assert_eq!(read(&place, &id)[0]["failed"], true);
    assert!(!place.project().join("no").exists());
}

#[test]
fn a_server_is_never_started_from_the_copy_of_an_agent_nor_without_a_folder() {
    let place = Place::new();
    for (folder, command) in [("~/project", "bash /work/x.sh"), ("", "ls")] {
        let id = place.conversation(folder);
        will_ask(&place, command);
        talk(&place, &id);
        assert_eq!(read(&place, &id)[0]["failed"], true, "{command}");
    }
}
