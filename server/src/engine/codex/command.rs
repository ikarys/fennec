//! How Codex is started: in the sandbox, with the login of the user, which nothing the agent runs can reach.
//!
//! The program needs the login to answer, and it runs in the same sandbox as what the model asks for. So there are two
//! walls. Codex puts each command of the agent, and each change of a file, in a sandbox of its own inside ours: Fennec
//! gives it one where the folder of the login cannot be opened. It is told so by a file the agent cannot change, and a
//! turn only starts once Codex said it took it. And nothing the agent writes is ever run by the program itself: what it
//! starts is in folders that are read-only.

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::engine::sandbox::WORK;

/// Where the program is, inside, with the ones it comes with.
pub const PROGRAM: &str = "/opt/codex";
/// Where its login and its settings are, inside.
pub const HOME: &str = "/home/agent/codex";
/// Where it finds what it is given for a turn, inside.
pub const GIVEN: &str = "/opt/given";
/// The file of its settings, in its folder.
pub const SETTINGS: &str = "config.toml";
/// The name of the walls of the agent, in its settings.
pub const PROFILE: &str = "fennec";

/// What the program writes beside the login, which has no reason to outlive a turn.
const PASSING: [&str; 8] = [
    ".tmp",
    "home",
    "log",
    "shell_snapshots",
    "skills",
    "state",
    "thread-writer-locks",
    "tmp",
];
/// What it can do that would run something outside of the walls, or that Fennec does not show.
const OFF: [&str; 10] = [
    "apps",
    "browser_use",
    "computer_use",
    "goals",
    "hooks",
    "image_generation",
    "in_app_browser",
    "memories",
    "plugins",
    "shell_snapshot",
];
/// Where the agent writes. Codex protects the last ones by itself when they are not named, git included.
const OPEN: [&str; 7] = [
    WORK,
    "/tmp",
    "/home/agent",
    "/work/.git",
    "/work/.codex",
    "/work/.agents",
    "/work/.aws",
];

/// The folders that are empty at each turn.
pub fn emptied() -> Vec<String> {
    PASSING.map(|name| format!("{HOME}/{name}")).into()
}

/// Its settings. `path` is where the commands of the agent look for programs.
///
/// A repository can hold settings, hooks and servers that would run with the login at hand: Codex obeys them in a folder
/// it trusts, and trusts the one it starts in unless it is told otherwise.
pub fn settings(path: &str) -> String {
    let off: String = OFF.map(|name| format!("{name} = false\n")).concat();
    let open: String = OPEN
        .map(|place| format!("\"{place}\" = \"write\"\n"))
        .concat();
    // A text of JSON is one of TOML too.
    let path = json!(path);
    format!(
        "default_permissions = \"{PROFILE}\"\n\
         approval_policy = \"never\"\n\
         check_for_update_on_startup = false\n\
         cli_auth_credentials_store = \"file\"\n\
         project_doc_max_bytes = 0\n\
         allow_login_shell = false\n\
         web_search = \"live\"\n\
         [shell_environment_policy]\n\
         inherit = \"none\"\n\
         set = {{ HOME = \"/home/agent\", LANG = \"C.UTF-8\", PATH = {path} }}\n\
         [features]\n{off}\
         [skills.bundled]\n\
         enabled = false\n\
         [permissions.{PROFILE}.filesystem]\n\
         \":root\" = \"read\"\n{open}\
         \"{HOME}\" = \"deny\"\n\
         [permissions.{PROFILE}.network]\n\
         enabled = true\n\
         [projects.\"{WORK}\"]\n\
         trust_level = \"untrusted\"\n"
    )
}

/// The program and its environment, for the command that runs in the sandbox.
pub fn program() -> Vec<String> {
    let set = [
        ("CODEX_HOME", HOME.to_owned()),
        ("CODEX_SQLITE_HOME", format!("{HOME}/state")),
        ("HOME", format!("{HOME}/home")),
        // No program there: what the agent leaves in its own is never run on this side of the wall.
        ("PATH", GIVEN.into()),
    ];
    let mut words = vec!["/usr/bin/env".into()];
    words.extend(set.map(|(name, value)| format!("{name}={value}")));
    words.extend([format!("{PROGRAM}/bin/codex"), "app-server".into()]);
    words
}

/// What of the user's machine the program sees: its login, and the sessions of one conversation.
pub fn kept(login: &Path, sessions: &Path) -> [(PathBuf, String); 2] {
    [
        (login.into(), HOME.into()),
        (sessions.into(), format!("{HOME}/sessions")),
    ]
}
