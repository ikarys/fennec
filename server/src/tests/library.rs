//! How the user arranges their sessions: order and pins of the projects, groups inside them.

use serde_json::{Value, json};

use super::place::Place;

/// The tree in short: each project with its pin, its own sessions and its groups.
fn drawn(tree: &Value) -> Vec<String> {
    let titles = |branch: &Value| {
        let sessions = branch["sessions"].as_array().unwrap().iter();
        let ids = sessions.map(|one| {
            let under = one["under"].as_array().unwrap().iter();
            let under: String = under
                .map(|low| format!(">{}", low["id"].as_str().unwrap()))
                .collect();
            one["id"].as_str().unwrap().to_owned() + &under
        });
        ids.collect::<Vec<_>>().join(",")
    };
    let projects = tree["projects"].as_array().unwrap().iter();
    projects
        .map(|project| {
            let groups = project["groups"].as_array().unwrap().iter();
            let groups: String = groups
                .map(|group| format!(" {}[{}]", group["name"].as_str().unwrap(), titles(group)))
                .collect();
            let pin = if project["pinned"] == true { "*" } else { "" };
            let label = project["label"].as_str().unwrap();
            format!("{pin}{label}[{}]{groups}", titles(project))
        })
        .collect()
}

/// The whole tree, in short.
fn tree(place: &Place) -> Vec<String> {
    drawn(&place.get("/api/conversations").body)
}

/// Posts something that must be done.
fn done(place: &Place, path: &str, body: &Value) {
    let answer = place.post(path, body);
    assert_eq!(answer.status, 200, "{path}: {answer:?}");
}

/// The folder of the test, as projects are named.
fn key(place: &Place) -> String {
    place.project().display().to_string()
}

#[test]
fn a_session_lives_in_a_group_of_its_project_and_follows_its_name() {
    let place = Place::new();
    let (id, key) = (place.conversation("~/project"), key(&place));
    let before = place.show(&id)["updated"].clone();
    done(
        &place,
        "/api/groups",
        &json!({ "project": key, "name": " UI " }),
    );
    assert_eq!(tree(&place), [format!("project[{id}] UI[]")]);

    place.act(&id, "settings", &json!({ "group": "UI" }));
    assert_eq!(tree(&place), [format!("project[] UI[{id}]")]);
    let page = place.show(&id);
    assert_eq!(
        (&page["group"], &page["groups"]),
        (&json!("UI"), &json!(["UI"]))
    );
    done(
        &place,
        "/api/groups/rename",
        &json!({ "project": key, "name": "UI", "to": "Screens" }),
    );
    assert_eq!(tree(&place), [format!("project[] Screens[{id}]")]);
    assert_eq!(place.show(&id)["updated"], before, "a move is not a change");

    done(
        &place,
        "/api/groups/remove",
        &json!({ "project": key, "name": "Screens" }),
    );
    assert_eq!(tree(&place), [format!("project[{id}]")]);
}

#[test]
fn a_new_session_starts_in_the_group_it_was_asked_in() {
    let place = Place::new();
    let (first, key) = (place.conversation("~/project"), key(&place));
    done(
        &place,
        "/api/groups",
        &json!({ "project": key, "name": "UI" }),
    );
    let made = place.post(
        "/api/conversations",
        &json!({ "source": "~/project", "group": "UI" }),
    );
    let id = made.body["id"].as_str().unwrap();
    assert_eq!(tree(&place), [format!("project[{first}] UI[{id}]")]);

    let refused = place.post(
        "/api/conversations",
        &json!({ "source": "~/project", "group": "Nope" }),
    );
    assert_eq!(refused.status, 409);
    assert_eq!(tree(&place), [format!("project[{first}] UI[{id}]")]);
}

#[test]
fn a_session_goes_under_another_one_and_back() {
    let place = Place::new();
    let (top, key) = (place.conversation("~/project"), key(&place));
    let low = place.conversation("~/project");
    let loose = place.conversation("");
    let heads = |id: &str| {
        let page = place.show(id);
        let heads = page["heads"].as_array().unwrap().iter();
        let ids: Vec<_> = heads
            .map(|one| one["id"].as_str().unwrap().to_owned())
            .collect();
        ids
    };
    assert_eq!(
        heads(&low),
        std::slice::from_ref(&top),
        "neither itself nor another project"
    );
    let page = place.act(&low, "settings", &json!({ "under": top }));
    assert_eq!(page["above"], json!(top));
    assert_eq!(heads(&top), Vec::<String>::new(), "it has one under it");
    let none = format!("No folder[{loose}]");
    assert_eq!(
        tree(&place),
        [format!("project[{top}>{low}]"), none.clone()]
    );
    for (id, above) in [(&top, &low), (&top, &top), (&loose, &top)] {
        let path = format!("/api/conversations/{id}/settings");
        assert_eq!(place.post(&path, &json!({ "under": above })).status, 409);
    }

    done(
        &place,
        "/api/groups",
        &json!({ "project": key, "name": "UI" }),
    );
    place.act(&top, "settings", &json!({ "group": "UI" }));
    let place = place.restart();
    assert_eq!(tree(&place)[0], format!("project[] UI[{top}>{low}]"));
    place.act(&low, "settings", &json!({ "group": "" }));
    assert_eq!(tree(&place), [format!("project[{low}] UI[{top}]"), none]);
}

#[test]
fn projects_keep_the_place_and_the_pin_the_user_gave() {
    let place = Place::new();
    let (loose, own) = (place.conversation(""), place.conversation("~/project"));
    let (none, project) = (format!("No folder[{loose}]"), format!("project[{own}]"));
    assert_eq!(tree(&place), [project.clone(), none.clone()]);
    done(
        &place,
        "/api/projects/pin",
        &json!({ "key": "none", "on": true }),
    );
    assert_eq!(tree(&place), [format!("*{none}"), project.clone()]);
    done(
        &place,
        "/api/projects/place",
        &json!({ "key": key(&place), "beside": "none", "after": false }),
    );
    let arranged = [format!("*{project}"), format!("*{none}")];
    assert_eq!(tree(&place), arranged);
    assert_eq!(tree(&place.restart()), arranged);
}

#[test]
fn what_makes_no_sense_is_refused() {
    let place = Place::new();
    let (id, key) = (place.conversation("~/project"), key(&place));
    let group = |name: &str| json!({ "project": key, "name": name });
    done(&place, "/api/groups", &group("UI"));
    for (path, body) in [
        ("/api/groups", group("  ")),
        ("/api/groups", group("ui")),
        ("/api/groups/remove", group("Nope")),
        (
            "/api/groups/rename",
            json!({ "project": key, "name": "UI", "to": "" }),
        ),
    ] {
        assert_eq!(place.post(path, &body).status, 409, "{path} {body}");
    }
    let settings = format!("/api/conversations/{id}/settings");
    assert_eq!(
        place.post(&settings, &json!({ "group": "Nope" })).status,
        409
    );
    for (path, body) in [
        ("/api/groups", json!({ "project": "/nope", "name": "UI" })),
        ("/api/projects/pin", json!({ "key": "/nope", "on": true })),
        (
            "/api/projects/place",
            json!({ "key": key, "beside": "/nope", "after": true }),
        ),
    ] {
        assert_eq!(place.post(path, &body).status, 404, "{path} {body}");
    }
    assert_eq!(tree(&place), [format!("project[{id}] UI[]")]);
}

#[test]
fn the_tree_keeps_what_is_looked_for() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.writes("b.txt", "new\n", "done");
    place.talk(&id, "Paint the door");
    let quiet = place.conversation("");
    let found = |query: &str| drawn(&place.get(&format!("/api/conversations?{query}")).body);
    let door = [format!("project[{id}]")];
    assert_eq!(found("find=DOOR%20project"), door);
    assert_eq!(found("only=you"), door);
    assert_eq!(found("find=the%20today"), door);
    assert_eq!(found("find=the%2028/12/2001"), Vec::<String>::new());
    let said = place.get("/api/conversations?find=done").body;
    let line = &said["projects"][0]["sessions"][0]["found"];
    assert_eq!(
        (&line["word"], &line["before"]),
        (&json!("done"), &json!(""))
    );
    assert_eq!(found("find=window"), Vec::<String>::new());
    assert_eq!(
        found("find="),
        [door[0].clone(), format!("No folder[{quiet}]")]
    );
    let all = place.get("/api/conversations?only=working").body;
    assert_eq!((&all["you"], &all["working"]), (&json!(1), &json!(0)));
    assert_eq!(all["empty"], "Nothing here now.");
}

#[test]
fn a_project_leaves_with_its_sessions_and_its_folder_stays() {
    let place = Place::new();
    let (one, two, key) = (
        place.conversation("~/project"),
        place.conversation("~/project"),
        key(&place),
    );
    let other = place.conversation("");
    place.act(&two, "settings", &json!({ "archived": true }));
    done(
        &place,
        "/api/groups",
        &json!({ "project": key, "name": "UI" }),
    );
    done(
        &place,
        "/api/projects/pin",
        &json!({ "key": key, "on": true }),
    );
    let project = place.get("/api/conversations").body["projects"][0].clone();
    assert_eq!(project["leaving"]["held"], "");
    let loss = project["leaving"]["loss"].as_str().unwrap();
    assert!(loss.contains("2 sessions, 1 of them archived"), "{loss}");

    let gone = json!({ "key": key });
    done(&place, "/api/projects/remove", &gone);
    assert_eq!(tree(&place), [format!("No folder[{other}]")]);
    assert!(!place.copy(&one, "").exists() && !place.copy(&two, "").exists());
    assert!(place.project().join("a.txt").exists());
    assert_eq!(place.post("/api/projects/remove", &gone).status, 404);
    // Opened again, it is new: nothing of its arrangement is left.
    let again = place.conversation("~/project");
    let project = format!("project[{again}]");
    assert!(tree(&place).contains(&project), "{:?}", tree(&place));
}

#[test]
fn a_project_is_put_away_and_comes_back_with_what_is_taken_up_in_it() {
    let place = Place::new();
    let (one, two, key) = (
        place.conversation("~/project"),
        place.conversation("~/project"),
        key(&place),
    );
    let none = format!("No folder[{}]", place.conversation(""));
    let put = |place: &Place, on: bool| {
        let body = json!({ "key": key, "on": on });
        done(place, "/api/projects/archive", &body);
    };
    let whole = tree(&place);
    put(&place, true);
    let place = place.restart();
    assert_eq!(tree(&place), std::slice::from_ref(&none));
    let away = place.get("/api/conversations?only=archived").body;
    assert_eq!(drawn(&away), whole[..1]);
    assert_eq!(away["projects"][0]["archived"], true);
    put(&place, false);
    assert_eq!(tree(&place), whole);

    put(&place, true);
    place.act(&one, "settings", &json!({ "archived": false }));
    assert_eq!(tree(&place), whole, "one of its sessions was taken back");

    put(&place, true);
    place.conversation("~/project");
    let all = place.get("/api/conversations").body;
    assert_eq!(all["projects"][0]["holds"]["all"], 3, "{one} {two}");

    let nope = json!({ "key": "/nope", "on": true });
    assert_eq!(place.post("/api/projects/archive", &nope).status, 404);
}

#[test]
fn a_project_with_a_session_under_way_stays_whole() {
    let place = Place::new();
    let (quiet, busy, key) = (
        place.conversation("~/project"),
        place.conversation("~/project"),
        key(&place),
    );
    place.does(|_, stop| {
        while !stop.is_set() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Ok("stopped".into())
    });
    let said = format!("/api/conversations/{busy}/messages");
    done(&place, &said, &json!({ "text": "go" }));
    let answer = place.post("/api/projects/remove", &json!({ "key": key }));
    assert_eq!(answer.status, 409, "{answer:?}");
    let away = json!({ "key": key, "on": true });
    assert_eq!(place.post("/api/projects/archive", &away).status, 409);
    assert!(place.copy(&quiet, "work").exists() && place.copy(&busy, "work").exists());
    done(
        &place,
        &format!("/api/conversations/{busy}/stop"),
        &json!({}),
    );
    place.rest(&busy);
}

#[test]
fn a_new_request_finds_the_folders_and_what_waits() {
    let place = Place::new();
    let id = place.conversation("~/project");
    place.writes("b.txt", "new\n", "done");
    place.talk(&id, "Paint the door");
    place.conversation("");
    let all = place
        .get("/api/conversations?find=nothing%20has%20this")
        .body;
    assert_eq!(all["projects"], json!([]));
    let waiting = all["waiting"].as_array().unwrap();
    assert_eq!((waiting.len(), &waiting[0]["id"]), (1, &json!(id)));
    let recent = all["recent"].as_array().unwrap();
    assert_eq!(recent.len(), 1, "no folder is not one");
    let folder = (
        &recent[0]["path"],
        &recent[0]["folder"],
        &recent[0]["label"],
    );
    assert_eq!(
        folder,
        (&json!("~/project"), &json!(key(&place)), &json!("project"))
    );
}
