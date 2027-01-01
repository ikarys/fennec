//! `fennec service` and the service part of `install.sh`, with a `systemctl` that only writes what it is asked.
//!
//! The Fennec of who runs these tests is never reached: the program only finds the false `systemctl`, and the folders
//! and the bus of the session are replaced by ones that do not exist.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

/// The program under test.
const FENNEC: &str = env!("CARGO_BIN_EXE_fennec");
/// Where the false `systemctl` is.
const FAKE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake");
/// The calls of a first installation, once a session was found.
const INSTALLED: [&str; 2] = ["daemon-reload", "enable --now fennec"];

/// A user with nothing but a session, in a folder that goes away.
struct User(TempDir);

impl User {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    /// One whose unit holds this.
    fn with_unit(text: &str) -> Self {
        let user = Self::new();
        fs::create_dir_all(user.unit().parent().unwrap()).unwrap();
        fs::write(user.unit(), text).unwrap();
        user
    }

    fn unit(&self) -> PathBuf {
        self.at("config/systemd/user/fennec.service")
    }

    /// A program that lives in this folder, and cannot reach the real session.
    fn command(&self, program: &str, path: &str) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(self.0.path())
            .env("PATH", path)
            .env("FAKE", self.0.path())
            .env("HOME", self.at("home"))
            .env("XDG_CONFIG_HOME", self.at("config"))
            .env("XDG_RUNTIME_DIR", self.at("no-session"))
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
            .env_remove("FENNEC_SERVICE");
        command
    }

    /// `fennec service WORD`.
    fn service(&self, word: &str) -> Output {
        let mut command = self.command(FENNEC, FAKE);
        command.args(["service", word]).output().unwrap()
    }

    /// `install.sh`, with this binary, in this folder of the user.
    fn script(&self, binary: &str, folder: &str, service: &str) -> Output {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../install.sh");
        let mut command = self.command("/bin/sh", &format!("{FAKE}:/usr/bin:/bin"));
        command
            .arg(script)
            .env("FENNEC_LOCAL_BINARY", binary)
            .env("FENNEC_INSTALL_DIR", folder)
            .env("FENNEC_SERVICE", service);
        command.output().unwrap()
    }

    /// What systemd was asked, without the question of whether it is there.
    fn calls(&self) -> Vec<String> {
        let calls = fs::read_to_string(self.at("calls")).unwrap_or_default();
        let calls = calls.lines().filter(|call| *call != "show-environment");
        calls.map(Into::into).collect()
    }

    /// Makes the false `systemctl` refuse this word.
    fn refuses(&self, word: &str) {
        fs::write(self.at(&format!("fails-{word}")), "").unwrap();
    }
}

fn said(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn complained(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn install_writes_the_unit_then_starts_it() {
    let user = User::new();
    let done = user.service("install");
    assert!(done.status.success(), "{}", complained(&done));
    assert_eq!(user.calls(), INSTALLED);
    let unit = fs::read_to_string(user.unit()).unwrap();
    assert!(unit.contains(&format!("ExecStart=\"{FENNEC}\" serve\n")));
    assert!(unit.contains(&format!("Environment=\"PATH={FAKE}\"\n")));
}

#[test]
fn install_leaves_a_unit_that_exists() {
    let user = User::with_unit("mine");
    let done = user.service("install");
    assert!(done.status.success() && said(&done).contains("already installed"));
    assert!(user.calls().is_empty());
    assert_eq!(fs::read_to_string(user.unit()).unwrap(), "mine");
}

#[test]
fn start_stop_and_restart_are_passed_on() {
    for word in ["start", "stop", "restart"] {
        let user = User::with_unit("mine");
        assert!(user.service(word).status.success());
        assert_eq!(user.calls(), [format!("{word} fennec")]);
    }
}

#[test]
fn nothing_is_asked_of_a_service_that_is_not_installed() {
    for word in ["start", "stop", "restart", "uninstall"] {
        let user = User::new();
        let refused = user.service(word);
        assert_eq!(refused.status.code(), Some(1));
        assert!(complained(&refused).contains("not installed"));
        assert!(user.calls().is_empty());
    }
}

#[test]
fn a_word_it_does_not_know_asks_nothing() {
    let user = User::with_unit("mine");
    let refused = user.service("stopp");
    assert!(!refused.status.success() && complained(&refused).contains("usage: fennec"));
    assert!(!user.at("calls").exists());
}

#[test]
fn what_systemd_refuses_is_shown() {
    let user = User::with_unit("mine");
    user.refuses("start");
    let refused = user.service("start");
    assert_eq!(refused.status.code(), Some(1));
    let why = complained(&refused);
    assert!(why.contains("systemd refuses start"), "{why}");
    assert!(
        why.contains("systemctl --user start fennec failed"),
        "{why}"
    );
}

#[test]
fn without_a_session_it_says_to_serve() {
    for word in ["start", "stop", "restart", "status", "install", "uninstall"] {
        let user = User::new();
        user.refuses("show-environment");
        let refused = user.service(word);
        assert_eq!(refused.status.code(), Some(1));
        assert!(complained(&refused).contains("run `fennec serve` instead"));
        assert!(user.calls().is_empty() && !user.unit().exists());
    }
    // No systemd at all, as on macOS.
    let user = User::new();
    let mut command = user.command(FENNEC, "/nonexistent");
    let refused = command.args(["service", "install"]).output().unwrap();
    assert!(complained(&refused).contains("run `fennec serve` instead"));
}

#[test]
fn uninstall_stops_it_and_only_removes_the_unit() {
    let user = User::new();
    user.service("install");
    let changes = user.unit().with_extension("service.d");
    fs::create_dir(&changes).unwrap();
    fs::remove_file(user.at("calls")).unwrap();
    let done = user.service("uninstall");
    assert!(done.status.success(), "{}", complained(&done));
    assert_eq!(user.calls(), ["disable --now fennec", "daemon-reload"]);
    assert!(!user.unit().exists() && changes.exists() && Path::new(FENNEC).exists());
    assert!(said(&done).contains("fennec.service.d") && !said(&done).contains("it held"));
}

#[test]
fn uninstall_shows_what_the_unit_of_another_binary_held() {
    let user = User::new();
    user.service("install");
    let unit = fs::read_to_string(user.unit()).unwrap();
    let unit = unit.replace(FENNEC, "/opt/fennec");
    fs::write(user.unit(), &unit).unwrap();
    let done = user.service("uninstall");
    assert!(said(&done).contains(&format!("it held:\n{unit}")));
    assert!(!user.unit().exists());
}

#[test]
fn uninstall_leaves_a_unit_changed_by_hand_as_it_runs() {
    let user = User::with_unit("[Service]\nExecStart=/my/own serve\n");
    let refused = user.service("uninstall");
    assert_eq!(refused.status.code(), Some(1));
    assert!(complained(&refused).contains("changed by hand"));
    assert!(user.calls().is_empty() && user.unit().exists());
}

#[test]
fn a_service_that_cannot_be_stopped_keeps_its_unit() {
    let user = User::new();
    user.service("install");
    user.refuses("disable");
    assert_eq!(user.service("uninstall").status.code(), Some(1));
    assert!(user.unit().exists());
}

#[test]
fn status_says_where_it_runs() {
    let user = User::with_unit("mine");
    // Any program of ours, with the port a unit would give it.
    let mut running = Command::new("sleep");
    let mut running = running
        .arg("60")
        .env("FENNEC_PORT", "5123")
        .spawn()
        .unwrap();
    let told = format!("MainPID={}\nActiveState=active\n", running.id());
    fs::write(user.at("show"), told).unwrap();
    let status = user.service("status");
    running.kill().unwrap();
    running.wait().unwrap();
    assert_eq!(said(&status), "running at http://127.0.0.1:5123\n");
    assert_eq!(status.status.code(), Some(0));
}

#[test]
fn status_tells_stopped_from_not_installed() {
    let user = User::with_unit("mine");
    fs::write(user.at("show"), "MainPID=0\nActiveState=failed\n").unwrap();
    let status = user.service("status");
    assert_eq!(said(&status), "installed, not running (failed)\n");
    assert_eq!(status.status.code(), Some(3));

    fs::remove_file(user.unit()).unwrap();
    let status = user.service("status");
    assert!(said(&status).starts_with("not installed"));
    assert_eq!(status.status.code(), Some(4));

    user.refuses("show");
    let status = user.service("status");
    assert!(complained(&status).contains("systemd refuses show"));
    assert_eq!(status.status.code(), Some(1));
}

#[test]
fn the_script_has_the_binary_install_its_service() {
    let user = User::new();
    let done = user.script(FENNEC, "my 100% $apps", "");
    assert!(done.status.success(), "{}", complained(&done));
    assert_eq!(user.calls(), INSTALLED);
    let unit = fs::read_to_string(user.unit()).unwrap();
    assert!(unit.contains("/my 100%% $apps/fennec\" serve\n"), "{unit}");
    assert!(unit.contains(&format!("\"PATH={FAKE}:/usr/bin:/bin\"")));
}

#[test]
fn the_script_restarts_a_service_that_runs_unless_told_to_keep_it() {
    for (service, active, calls) in [
        (
            "",
            true,
            &["is-active --quiet fennec", "restart fennec"][..],
        ),
        ("", false, &["is-active --quiet fennec"]),
        ("keep", true, &[]),
        ("none", true, &[]),
    ] {
        let user = User::with_unit("mine");
        if active {
            fs::write(user.at("active"), "").unwrap();
        }
        assert!(user.script(FENNEC, "bin", service).status.success());
        assert_eq!(user.calls(), calls, "{service} {active}");
        assert_eq!(fs::read_to_string(user.unit()).unwrap(), "mine");
    }
}

#[test]
fn the_script_only_warns_without_a_session() {
    let user = User::new();
    user.refuses("show-environment");
    let done = user.script(FENNEC, "bin", "");
    assert!(done.status.success() && user.at("bin/fennec").exists());
    assert!(complained(&done).contains("warning: no systemd user session"));
    assert!(!user.unit().exists());
}

#[test]
fn the_script_says_when_the_version_has_no_such_command() {
    let user = User::new();
    let old = user.at("old");
    fs::write(&old, "#!/bin/sh\necho usage >&2\nexit 1\n").unwrap();
    let refused = user.script(old.to_str().unwrap(), "bin", "");
    assert_eq!(refused.status.code(), Some(1));
    assert!(complained(&refused).contains("start it by hand (fennec serve)"));
    assert!(user.at("bin/fennec").exists() && !user.unit().exists());
}
