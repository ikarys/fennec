//! The factory, from the work that is given to what the user finds when they come back.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use fennec_core::conversation::{Conversation, Phase};
use fennec_core::factory::agent::{Rights, Wake};
use serde_json::{Value, json};

use crate::review::git::tests::{git, repository};
use crate::tests::place::{Place, done, log};

/// A reader who agrees.
const OK: &str = r#"{"ok": true, "why": "fine"}"#;
/// A commit message.
const MESSAGE: &str = r#"{"analysis": "a", "message": "feat: b"}"#;

/// Hires the first team. Gives the ids of Iris, Hugo, Sam, Vera and Ada.
pub fn hire(place: &Place) -> Vec<String> {
    post(place, "start-up", &json!({}));
    place.team(|team| team.agents.iter().map(|agent| agent.id.clone()).collect())
}

/// Posts to the factory, which must not refuse.
pub fn post(place: &Place, path: &str, body: &Value) -> Value {
    let done = place.post(&format!("/api/factory/{path}"), body);
    assert_eq!(done.status, 200, "{path}: {done:?}");
    done.body
}

/// Gives a task on the project. Gives the id of its work.
pub fn give(place: &Place, to: &str) -> String {
    let given = json!({ "to": to, "project": place.project(), "text": "say two" });
    post(place, "tasks", &given)["work"]
        .as_str()
        .unwrap()
        .into()
}

/// What the screen shows, per shelf: its name, and the words of each line.
pub fn board(place: &Place) -> Vec<(String, Vec<String>)> {
    let view = place.get("/api/factory").body;
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    let shelves = view["board"].as_array().unwrap().iter();
    shelves
        .map(|shelf| {
            let lines = shelf["lines"].as_array().unwrap().iter();
            (
                text(&shelf["name"]),
                lines.map(|line| text(&line["label"])).collect(),
            )
        })
        .collect()
}

/// Has the last agent wake up for something, on the project.
pub fn awake(place: &Place, wake: Wake, may: Rights) -> String {
    let project = place.project().display().to_string();
    place.team(|team| {
        let agent = team.agents.last_mut().unwrap();
        (agent.wake, agent.may, agent.projects) = (wake, may, vec![project]);
        agent.turn(true, 0.0).unwrap();
        agent.id.clone()
    })
}

/// Waits for the work that is `at` in the order they were made.
fn over(place: &Place, at: usize) -> Conversation {
    let id = place.works()[at].id.clone();
    place.rest(&id);
    place.works().into_iter().find(|c| c.id == id).unwrap()
}

/// Waits for something that is about to be true.
pub fn soon(is: impl Fn() -> bool) {
    let start = Instant::now();
    while !is() {
        assert!(start.elapsed() < Duration::from_secs(10), "it never came");
        thread::sleep(Duration::from_millis(10));
    }
}

/// A commit of the user.
fn commit(place: &Place, name: &str) {
    fs::write(place.project().join(name), name).unwrap();
    git(&place.project(), &["add", "."]);
    git(&place.project(), &["commit", "-qm", &format!("add {name}")]);
}

/// The next turn waits to be let go, then writes a file and answers.
pub fn waits(place: &Place, path: &'static str, answer: String) -> Sender<()> {
    let (go, wait) = channel();
    place.does(move |work, _| {
        wait.recv().unwrap();
        fs::write(work.join(path), "new\n").unwrap();
        Ok(answer)
    });
    go
}

/// Makes a workflow of these steps.
fn flow(place: &Place, steps: &[&str]) -> String {
    let id = post(place, "flows", &json!({}))["id"].clone();
    let id = id.as_str().unwrap().to_owned();
    for who in steps {
        let add = json!({ "do": "add", "who": who, "spot": { "at": "last" } });
        post(place, &format!("flows/{id}"), &add);
    }
    id
}

const READS: Rights = Rights {
    write: false,
    run: true,
    commit: false,
};
const COMMITS: Rights = Rights {
    write: true,
    run: true,
    commit: true,
};

#[test]
fn who_only_reads_changes_nothing_and_its_word_is_the_result() {
    let place = Place::new();
    let team = hire(&place);
    place.team(|team| team.agents[3].may.run = false);
    place.writes("b.txt", "mine", done("a.txt says one, not two"));
    let id = give(&place, &team[3]);
    let c = place.rest(&id);
    assert_eq!(
        (&c["phase"], &c["sheet"]["report"]["done"][0]),
        (&"done".into(), &"a.txt says one, not two".into())
    );
    assert_eq!(c["approval"], Value::Null);
    assert!(!place.copy(&id, "work").join("b.txt").exists());
    // Nobody else was asked, and it had no shell.
    assert_eq!(place.shells(), [false]);
    let told = &place.prompts()[0];
    assert!(
        told.contains("You are Vera, Reviewer") && told.contains("no shell"),
        "{told}"
    );
    assert_eq!(
        board(&place),
        [("project".to_owned(), vec!["Finished: tick it".to_owned()])]
    );
    // It is not a session.
    assert_eq!(place.get("/api/conversations").body["projects"], json!([]));
}

#[test]
fn a_workflow_goes_from_one_to_the_other_and_back_and_calls_the_user() {
    let place = Place::new();
    let team = hire(&place);
    let flow = flow(&place, &[&team[2], &team[3], "me"]);
    // Vera reads what Sam did and may send it back: nobody else reads it before.
    place.writes("a.txt", "two", done("says two"));
    place.says(r#"{"status": "refused", "summary": "a.txt has no end of line"}"#);
    place.writes("a.txt", "two\n", done("ends well"));
    place.says(done("it holds"));
    let id = give(&place, &flow);
    let c = place.rest(&id);
    assert_eq!(
        (&c["phase"], &c["standing"]["label"]),
        (&"blocked".into(), &"Waits for your yes".into())
    );
    let prompts = place.prompts();
    assert!(prompts[2].contains("Vera sent it back to you: a.txt has no end of line"));
    assert!(prompts[3].contains("Sam, ") && prompts[3].contains("ends well"));
    let turns = c["job"]["trail"].as_array().unwrap();
    let who: Vec<_> = turns
        .iter()
        .map(|turn| {
            (
                turn["face"]["name"].as_str().unwrap(),
                turn["ok"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        who,
        [
            ("Sam", true),
            ("Vera", false),
            ("Sam", true),
            ("Vera", true)
        ]
    );
    assert_eq!(place.get("/api/conversations").body["works"], 1);
    // The whole is looked at once the user agreed.
    for _ in 0..3 {
        place.says(OK);
    }
    place.act(&id, "messages", &json!({ "text": "Approve" }));
    let c = place.rest(&id);
    assert_eq!(
        (&c["phase"], &c["approval"]["tree"][0]["path"]),
        (&"done".into(), &"a.txt".into()),
        "{c:#}"
    );
}

#[test]
fn sessions_go_first_and_who_rests_starts_nothing() {
    let place = Place::new();
    let team = hire(&place);
    post(&place, "halt", &json!({ "on": true }));
    let first = give(&place, &team[1]);
    let second = give(&place, &team[1]);
    post(
        &place,
        &format!("agents/{}/on", team[1]),
        &json!({ "on": false }),
    );
    let given = json!({ "to": team[1], "project": "", "text": "more" });
    assert_eq!(place.post("/api/factory/tasks", &given).status, 409);
    assert_eq!(
        board(&place),
        [("project".into(), vec!["The factory is paused".into(); 2])]
    );
    post(&place, "halt", &json!({ "on": false }));
    assert_eq!(board(&place)[0].1[0], "Hugo is paused");
    post(&place, &format!("works/{second}/first"), &json!({}));
    let rows = place.get("/api/factory").body["board"][0]["lines"].clone();
    assert_eq!(rows[0]["id"], second.as_str());
    post(&place, &format!("works/{first}/remove"), &json!({}));
    assert!(!place.copy(&first, "").exists());
    place.says(done("read"));
    post(
        &place,
        &format!("agents/{}/on", team[1]),
        &json!({ "on": true }),
    );
    assert_eq!(place.rest(&second)["phase"], "done");
}

#[test]
fn a_new_commit_wakes_an_agent_and_quiet_works_do_not_pile_up() {
    let place = Place::new();
    repository(&place.project());
    hire(&place);
    awake(&place, Wake::Commit, READS);
    place.wake(0.0);
    assert!(place.works().is_empty());
    for name in ["b", "c"] {
        commit(&place, name);
        place.says(done("nothing to report"));
        let before = place.prompts().len();
        place.wake(0.0);
        soon(|| {
            place.prompts().len() > before && place.works().iter().all(|c| c.phase == Phase::Done)
        });
        let asked = place.prompts().pop().unwrap();
        assert!(asked.contains(&format!("add {name}")), "{asked}");
        place.wake(0.0);
    }
    soon(|| place.works().len() == 1);
    let works = place.works();
    assert_eq!((works.len(), works[0].job.as_ref().unwrap().checks), (1, 1));
}

#[test]
fn a_commit_an_agent_made_alone_wakes_nobody() {
    let place = Place::new();
    repository(&place.project());
    hire(&place);
    awake(&place, Wake::Commit, COMMITS);
    place.wake(0.0);
    commit(&place, "b");
    place.writes("c", "c", done("wrote c"));
    for answer in [OK, MESSAGE] {
        place.says(answer);
    }
    place.wake(0.0);
    let id = place.works()[0].id.clone();
    place.until(&id, |c| c["phase"] == "chat" && c["busy"] == false);
    assert!(git(&place.project(), &["log", "--format=%s"]).starts_with("feat: b\n"));
    place.wake(0.0);
    assert_eq!(place.works().len(), 1);
}

#[test]
fn an_agent_that_fails_twice_in_a_row_rests() {
    let place = Place::new();
    hire(&place);
    let id = awake(&place, Wake::Quarter, READS);
    place.wake(0.0);
    for at in 0..2 {
        // Nothing in the script: the engine fails each time.
        place.wake(1000.0 * f64::from(at + 1));
        assert_eq!(
            over(&place, usize::try_from(at).unwrap()).phase,
            Phase::OffTrack
        );
    }
    let rests = |place: &Place| place.team(|team| !team.agent(&id).unwrap().on);
    soon(|| rests(&place));
    let look = place.get(&format!("/api/factory?agent={id}")).body;
    assert!(
        look["agent"]["why"]
            .as_str()
            .unwrap()
            .starts_with("It paused itself"),
        "{look:#}"
    );
    place.wake(9000.0);
    assert_eq!(place.works().len(), 2);
}

#[test]
fn an_agent_gives_up_when_its_time_is_over() {
    let place = Place::new();
    let team = hire(&place);
    place.team(|team| team.agents[1].limit = 0);
    let c = place.rest(&give(&place, &team[1]));
    assert_eq!(c["phase"], "off_track");
    assert!(place.prompts().is_empty());
    assert!(
        c["sheet"]["report"]["evidence"]
            .as_str()
            .unwrap()
            .contains("ran out of time")
    );
}

#[test]
fn the_team_is_changed_from_the_page() {
    let place = Place::new();
    assert_eq!(place.get("/api/factory").body["blank"], true);
    let id = post(&place, "agents", &json!({}))["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let agent = format!("agents/{id}");
    let refused = place.post(&format!("/api/factory/{agent}/on"), &json!({ "on": true }));
    assert_eq!(refused.status, 409);
    let change =
        json!({ "name": "Rex", "mission": "look", "done": "seen", "projects": ["~/project"] });
    post(&place, &agent, &change);
    post(&place, &format!("{agent}/on"), &json!({ "on": true }));
    let gone = place.post(
        &format!("/api/factory/{agent}"),
        &json!({ "projects": ["/etc"] }),
    );
    assert!(gone.status >= 400);
    let place = place.restart();
    let look = place.get(&format!("/api/factory?agent={id}")).body;
    assert_eq!(
        (&look["agent"]["name"], &look["agent"]["on"]),
        (&"Rex".into(), &true.into())
    );
    assert_eq!(look["agent"]["folders"][0]["label"], "project");
    place.says(done("seen"));
    post(&place, &format!("{agent}/run"), &json!({}));
    assert_eq!(
        over(&place, 0).source.unwrap(),
        place.project().display().to_string()
    );
    post(&place, &format!("{agent}/remove"), &json!({}));
    assert_eq!(place.get("/api/factory").body["agents"], json!([]));
}

#[test]
fn who_only_reads_never_gets_more_whatever_the_user_adds() {
    let place = Place::new();
    let team = hire(&place);
    place.team(|team| team.agents[3].may.run = false);
    // A note while a workflow of readers is under way: it is done by one of them.
    let go = waits(&place, "b.txt", done("read"));
    let id = give(&place, &flow(&place, &[&team[3]]));
    soon(|| place.prompts().len() == 1);
    place.act(&id, "messages", &json!({ "text": "and c.txt" }));
    place.writes("c.txt", "mine", done("read again"));
    place.says(r#"{"summary": "both"}"#);
    go.send(()).unwrap();
    let c = place.rest(&id);
    assert_eq!(
        (&c["phase"], &c["approval"]),
        (&"done".into(), &Value::Null)
    );
    assert!(place.prompts()[1].contains("You are Vera"));
    // A question about a work that was stopped before it started.
    post(&place, "halt", &json!({ "on": true }));
    let id = give(&place, &team[3]);
    place.act(&id, "stop", &json!({}));
    place.writes("d.txt", "mine", "no");
    assert_eq!(place.talk(&id, "why?")["approval"], Value::Null);
    // The third one tells the whole work in a sentence, apart: it is nobody of the team.
    assert_eq!(place.shells(), [false, false, true, false]);
}

#[test]
fn more_work_asked_of_a_work_goes_to_its_own_team_without_a_plan() {
    let place = Place::new();
    let team = hire(&place);
    place.writes("a.txt", "two\n", done("says two"));
    for answer in [OK, OK, r#"{"removed": []}"#] {
        place.says(answer);
    }
    let id = give(&place, &flow(&place, &[&team[2]]));
    assert_eq!(place.rest(&id)["phase"], "done");
    let refused = place.post(&format!("/api/conversations/{id}/handoff"), &json!({}));
    assert_eq!(refused.status, 409);
    place.says("[[HANDOFF]]");
    let before = place.prompts().len();
    place.act(&id, "messages", &json!({ "text": "and three" }));
    place.until(&id, |_| place.prompts().len() > before + 1);
    let told = place.prompts()[before + 1].clone();
    assert!(
        told.contains("You are Sam") && told.contains("Notes from the user:\nand three"),
        "{told}"
    );
}

#[test]
fn only_who_may_commit_alone_can_be_told_to() {
    let place = Place::new();
    repository(&place.project());
    let team = hire(&place);
    let may = |who: &str| {
        place.writes("a.txt", "two\n", done("says two"));
        let id = give(&place, who);
        let c = place.rest(&id);
        let on = json!({ "auto_commit": true });
        let set = place.post(&format!("/api/conversations/{id}/settings"), &on);
        (c["approval"]["auto_commit"].clone(), set.status)
    };
    place.team(|team| team.agents[2].may.commit = false);
    assert_eq!(may(&team[2]), (Value::Null, 409));
    place.team(|team| team.agents[2].may.commit = true);
    assert_eq!(may(&flow(&place, &[&team[2]])), (Value::Null, 409));
    assert_eq!(may(&team[2]), (true.into(), 200));
}

#[test]
fn a_commit_that_failed_is_told_and_hides_no_other_commit() {
    let place = Place::new();
    repository(&place.project());
    hire(&place);
    let id = awake(&place, Wake::Commit, COMMITS);
    place.wake(0.0);
    commit(&place, "b");
    let go = waits(&place, "d", done("wrote d"));
    for answer in [OK, MESSAGE] {
        place.says(answer);
    }
    place.wake(0.0);
    soon(|| place.prompts().len() == 1);
    commit(&place, "c");
    fs::write(place.project().join(".git/index.lock"), "").unwrap();
    go.send(()).unwrap();
    let work = place.works()[0].id.clone();
    place.until(&work, |c| {
        let told = log(c)
            .last()
            .is_some_and(|said| said.starts_with("Git refused the commit"));
        told && c["busy"] == false
    });
    let seen = place.team(|team| team.agent(&id).unwrap().seen.clone());
    let head = git(&place.project(), &["rev-parse", "HEAD"]);
    assert_ne!(seen.values().next().unwrap(), head.trim());
}

#[test]
fn a_work_that_cannot_start_counts_as_a_failure() {
    let place = Place::new();
    let team = hire(&place);
    let id = awake(&place, Wake::Quarter, READS);
    let go = waits(&place, "x", done("read"));
    give(&place, &team[1]);
    soon(|| place.prompts().len() == 1);
    place.wake(1000.0);
    let base = place.copy(&place.works()[1].id, "base");
    let lock = |mode| fs::set_permissions(&base, fs::Permissions::from_mode(mode)).unwrap();
    lock(0o555);
    fs::write(place.project().join("new.txt"), "new").unwrap();
    go.send(()).unwrap();
    assert_eq!(over(&place, 1).phase, Phase::OffTrack);
    soon(|| place.team(|team| team.agent(&id).unwrap().failures) == 1);
    lock(0o755);
}

#[test]
fn an_agent_starts_in_all_its_projects_or_in_none() {
    let place = Place::new();
    let team = hire(&place);
    let project = place.project().display().to_string();
    place.team(|team| team.agents[1].projects = vec![project, "~/gone".into()]);
    let run = format!("/api/factory/agents/{}/run", team[1]);
    assert!(place.post(&run, &json!({})).status >= 400);
    assert!(place.works().is_empty());
}
