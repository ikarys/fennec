//! What the agent made, on addresses of its own.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::json;

use super::place::{Answer, Place};

/// Reads an address of a conversation: its files, or its app.
fn open(place: &Place, id: &str, app: bool, path: &str) -> Answer {
    let host = format!(
        "{}{}.localhost:{}",
        if app { "app-" } else { "" },
        id.trim_start_matches("c_"),
        place.port
    );
    place.request("GET", path, &[("Host", &host)], None)
}

#[test]
fn pages_are_served_on_an_address_that_cannot_use_the_api() {
    let place = Place::new();
    let id = place.conversation("");
    place.writes("site/index.html", "<p>é</p>", "ok");
    let c = place.talk(&id, "go");
    assert_eq!(
        (&c["pages"][0]["path"], &c["pages"][0]["kind"]),
        (&json!("site/index.html"), &json!("page"))
    );
    let page = open(&place, &id, false, "/site/");
    assert!(
        page.status == 200
            && page.body == "<p>é</p>"
            && page.headers.contains("text/html; charset=utf-8")
    );
    assert_eq!(open(&place, &id, false, "/api/conversations").status, 404);
    assert_eq!(open(&place, &id, false, "/state.json").status, 404);
    assert_eq!(open(&place, &id, true, "/").status, 404);
}

#[test]
fn a_file_is_shown_in_the_folder_of_the_user_once_it_is_the_same_there() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.writes("logo.svg", "<svg/>", "ok");
    place.talk(&id, "go");
    let shown = |path: &str| place.shown_at(&id, path);
    let copy = place.copy(&id, "work").canonicalize().unwrap();
    assert_eq!(shown("logo.svg"), Ok(copy.join("logo.svg")));
    let theirs = place.project().join("logo.svg");
    fs::write(&theirs, "<old/>").unwrap();
    assert_eq!(shown("logo.svg"), Ok(copy.join("logo.svg")));
    fs::write(&theirs, "<svg/>").unwrap();
    assert_eq!(shown("logo.svg"), Ok(theirs.canonicalize().unwrap()));
    assert_eq!(shown("../state.json"), Err(404));
    let address = format!("/api/conversations/{id}/reveal");
    let gone = place.post(&address, &json!({"path": "gone.png"}));
    assert_eq!(gone.status, 404);
}

#[test]
fn the_folder_of_the_project_is_shown_when_no_file_is_named() {
    let place = Place::new();
    let nowhere = place.conversation("");
    assert_eq!(place.shown_at(&nowhere, ""), Err(404));
    let id = place.conversation("~/project");
    let theirs = place.project().canonicalize().unwrap();
    assert_eq!(place.shown_at(&id, ""), Ok(theirs.clone()));
    fs::rename(&theirs, theirs.with_extension("moved")).unwrap();
    assert_eq!(place.shown_at(&id, ""), Err(404));
}

#[test]
fn the_tool_loads_nothing_from_elsewhere_and_a_page_is_not_held_to_it() {
    let place = Place::new();
    let id = place.conversation("");
    place.writes("index.html", "x", "ok");
    place.talk(&id, "go");
    let rule = "default-src 'self'";
    assert!(place.get("/api/conversations").headers.contains(rule));
    let page = open(&place, &id, false, "/");
    assert!(page.status == 200 && !page.headers.contains(rule));
}

#[test]
fn what_the_agent_runs_cannot_use_the_tool() {
    let place = Place::new();
    let ask = |method: &str, path: &str| {
        let url = format!("http://127.0.0.1:{}{path}", place.port);
        let request = ureq::http::Request::builder().method(method).uri(url);
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .into();
        let mut answer = agent.run(request.body("{}").unwrap()).unwrap();
        let said = answer.body_mut().read_to_string().unwrap();
        (answer.status().as_u16(), said)
    };
    for (method, path) in [
        ("GET", "/api/conversations"),
        ("GET", "/api/events"),
        ("POST", "/api/conversations"),
        ("GET", "/api/mind?key=0123"),
    ] {
        let (status, said) = ask(method, path);
        assert!(status == 401 && said.contains("paste the key"), "{path}");
        assert!(!said.contains(place.key()));
    }
    let (status, page) = ask("GET", "/");
    assert!(status != 401 && !page.contains(place.key()));
}

#[test]
fn a_text_is_read_in_passages() {
    let place = Place::new();
    let id = place.conversation("");
    place.writes("notes.md", "# Hi\n", "ok");
    assert_eq!(place.talk(&id, "go")["pages"][0]["kind"], "text");
    assert_eq!(
        place
            .get(&format!("/api/conversations/{id}/text?path=notes.md"))
            .body,
        json!([{ "mark": "same", "text": "# Hi\n" }])
    );
}

#[test]
fn an_app_runs_on_a_copy_and_starts_again_when_its_files_change() {
    let place = Place::new();
    let id = place.conversation("");
    place.writes(
        "preview.sh",
        "echo x > written; exec python3 -m http.server $PORT --bind 127.0.0.1",
        "ok",
    );
    assert_eq!(place.talk(&id, "go")["pages"][0]["kind"], "app");
    let wait = |path: &str, wanted: u16| {
        for _ in 0..200 {
            let answer = open(&place, &id, true, path);
            if answer.status == wanted {
                return answer;
            }
            assert!(
                answer.status != 503 || answer.body.as_str().unwrap().contains("Starting the app"),
                "{answer:?}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("the app never answered {wanted}");
    };
    assert_eq!(wait("/written", 200).body, "x\n");
    assert!(!place.copy(&id, "work").join("written").exists());
    place.writes("new.txt", "new", "ok");
    place.talk(&id, "more");
    assert_eq!(wait("/new.txt", 200).body, "new");
    place.writes("preview.sh", "echo 'no <module>'; exit 1", "ok");
    place.talk(&id, "break it");
    let mut seen = Vec::new();
    let told = (0..100).find_map(|_| {
        std::thread::sleep(Duration::from_millis(50));
        let answer = open(&place, &id, true, "/");
        let page = answer.body.as_str().unwrap_or_default().to_owned();
        seen.push((answer.status, page.clone()));
        page.contains("The app stopped").then_some(page)
    });
    let told = told.unwrap_or_else(|| panic!("never told that it stopped: {:?}", seen.last()));
    assert!(told.contains("no &lt;module>"), "{told}");
}

#[test]
fn an_app_is_stopped_and_started_again_by_the_user() {
    let place = Place::new();
    let id = place.conversation("");
    let address = format!("/api/conversations/{id}/app");
    let order = |what: &str| place.post(&address, &json!({ "do": what }));
    assert_eq!(order("restart").status, 404);
    place.writes(
        "preview.sh",
        "echo hello; exec python3 -m http.server $PORT --bind 127.0.0.1",
        "ok",
    );
    assert_eq!(place.talk(&id, "go")["app"]["state"], "off");
    let answers = || {
        (0..200).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            open(&place, &id, true, "/").status == 200
        })
    };
    assert!(answers());
    let seen = place.get(&address).body;
    assert_eq!(seen["state"], "running");
    assert!(seen["output"].as_str().unwrap().contains("hello"));
    let serving = || place.get("/api/conversations").body["serving"].clone();
    assert_eq!(serving(), json!(id));
    assert_eq!(order("stop").body["app"]["state"], "stopped");
    assert_eq!(serving(), json!(null));
    let again = order("restart").body;
    assert_eq!(again["app"]["state"], "running");
    assert_ne!(again["app"]["port"], seen["port"]);
    assert!(answers());
    assert_eq!(order("dance").status, 422);
}

#[test]
fn a_websocket_goes_through() {
    let place = Place::new();
    let id = place.conversation("");
    let app = "exec python3 -c \"
import os, socket
s = socket.create_server(('127.0.0.1', int(os.environ['PORT'])))
while True:
    c, _ = s.accept(); c.recv(9999)
    c.sendall(b'HTTP/1.1 101 Switching Protocols\\r\\nUpgrade: websocket\\r\\nConnection: Upgrade\\r\\n\\r\\n')
    c.sendall(b'got ' + c.recv(99)); c.close()\"";
    place.writes("preview.sh", app, "ok");
    place.talk(&id, "go");
    let host = format!(
        "app-{}.localhost:{}",
        id.trim_start_matches("c_"),
        place.port
    );
    for _ in 0..100 {
        let mut stream = TcpStream::connect(("127.0.0.1", place.port)).unwrap();
        write!(
            stream,
            "GET / HTTP/1.1\r\nHost: {host}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\r\n"
        )
        .unwrap();
        let mut lines = BufReader::new(stream.try_clone().unwrap())
            .lines()
            .map_while(Result::ok);
        if lines.next().is_some_and(|line| line.contains(" 101 ")) {
            assert!(lines.by_ref().any(|line| line.is_empty()));
            stream.write_all(b"ping\n").unwrap();
            assert_eq!(lines.next().unwrap(), "got ping");
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the app never answered");
}

#[test]
fn an_open_page_hears_about_changes() {
    let place = Place::new();
    let mut stream = TcpStream::connect(("127.0.0.1", place.port)).unwrap();
    write!(
        stream,
        "GET /api/events?key={} HTTP/1.1\r\nHost: localhost:{}\r\n\r\n",
        place.key(),
        place.port
    )
    .unwrap();
    let mut lines = BufReader::new(stream).lines().map_while(Result::ok);
    assert!(lines.by_ref().any(|line| line.is_empty()));
    let id = place.conversation("");
    place.says("hello");
    place.talk(&id, "hi");
    assert!(
        lines
            .take(10)
            .any(|line| line == format!(r#"data: {{"id":"{id}"}}"#))
    );
}

#[test]
fn a_session_deleted_while_its_app_writes_leaves_nothing() {
    let place = Place::new();
    let id = place.conversation("");
    let app = "while :; do mkdir -p out; echo x > out/$RANDOM.png; done";
    place.writes("preview.sh", app, "ok");
    place.talk(&id, "go");
    open(&place, &id, true, "/");
    let copy = || {
        let entries = std::fs::read_dir(place.copy(&id, "")).unwrap().flatten();
        let mut names = entries.map(|entry| entry.file_name().to_string_lossy().into_owned());
        names.any(|name| {
            name.starts_with("fennec-check-") && place.copy(&id, &name).join("out").exists()
        })
    };
    for _ in 0..200 {
        if copy() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(copy(), "the app runs beside the files of its session");
    let answer = place.post(&format!("/api/conversations/{id}/remove"), &json!({}));
    assert_eq!(answer.status, 200, "{answer:?}");
    assert!(!place.copy(&id, "").exists());
}

#[test]
fn a_file_of_the_preview_is_deleted_from_the_copy_and_waits_for_a_yes_in_the_folder() {
    let place = Place::new();
    fs::write(place.project().join("old.png"), "old").unwrap();
    let id = place.conversation("~/project");
    place.does(|work, _| {
        fs::write(work.join("old.png"), "new").unwrap();
        fs::write(work.join("made.png"), "x").unwrap();
        fs::write(work.join("code.rs"), "x").unwrap();
        fs::write(work.join("preview.sh"), "x").unwrap();
        std::os::unix::fs::symlink(work.join("code.rs"), work.join("link.png")).unwrap();
        fs::create_dir_all(work.join(".fennec")).unwrap();
        fs::write(work.join(".fennec/drawn.png"), "x").unwrap();
        Ok("ok".into())
    });
    let c = place.talk(&id, "go");
    let loss = |path: &str| {
        let pages = c["pages"].as_array().unwrap().iter();
        let mut pages = pages.filter(|page| page["path"] == path);
        pages.next().unwrap()["loss"].as_str().unwrap().to_owned()
    };
    assert!(loss("old.png").contains("once you accept it"));
    assert!(loss("made.png").contains("Nothing changes in your folder"));
    assert_eq!(loss("preview.sh"), "");

    let work = place.copy(&id, "work");
    for path in ["old.png", "made.png", "link.png", ".fennec/drawn.png"] {
        let c = place.act(&id, "delete", &json!({ "path": path }));
        let mut pages = c["pages"].as_array().unwrap().iter();
        assert!(pages.all(|page| page["path"] != path), "{path}");
        assert!(!work.join(path).exists(), "{path}");
    }
    assert!(work.join("code.rs").exists(), "a link goes alone");
    assert!(place.project().join("old.png").exists());
    let address = format!("/api/conversations/{id}/delete");
    for path in [
        "made.png",
        "code.rs",
        "preview.sh",
        "../base/old.png",
        "./old.png",
        "/etc/hosts",
        "",
    ] {
        let answer = place.post(&address, &json!({ "path": path }));
        assert_eq!(answer.status, 404, "{path}");
    }
    assert!(place.copy(&id, "base").join("old.png").exists());

    let done = place.act(&id, "accept", &json!({ "paths": ["old.png"] }));
    assert_eq!(done["applied"], json!(["old.png"]));
    assert!(!place.project().join("old.png").exists());
}
