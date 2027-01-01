//! How Claude Code is started: in the sandbox, with the login of the user, which nothing the agent runs can reach.
//!
//! The program needs the login to answer, and it runs in the same sandbox as what the model asks for. So there are two
//! walls. Each command of the agent runs in a second sandbox inside the first, where the folder of the login is empty and
//! where the processes outside of it are not seen. Its own tools that read and write files are refused that folder. And
//! nothing the agent writes is ever run by the program itself: it has no `PATH` but a folder that is read-only, and a home
//! of its own.

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::engine::Ask;

/// Where the program is, inside.
pub const PROGRAM: &str = "/opt/claude/claude";
/// Where its login and its settings are, inside.
pub const HOME: &str = "/home/agent/claude";
/// Where it finds what it is given for a turn, inside. Read-only: the agent would change its own walls there.
pub const GIVEN: &str = "/opt/given";
/// The file of the rules, among what is given.
pub const RULES: &str = "rules.md";
/// The file of the second wall, among what is given.
pub const WALL: &str = "wall";
/// The name of the lent tools' server, as the program calls it.
pub const LENDER: &str = "fennec";

/// What the program writes beside the login, which has no reason to outlive a turn.
const PASSING: [&str; 9] = [
    "backups",
    "debug",
    "home",
    "plans",
    "plugins",
    "rm-guard",
    "session-env",
    "sessions",
    "shell-snapshots",
];
/// What it can do besides running commands. A tool that is not named here is not there.
const TOOLS: &str = "Edit,Read,Write,NotebookEdit,WebFetch,WebSearch,Task";

/// Where a turn starts from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum From {
    /// Nothing: a new session.
    Nothing,
    /// The end of a session.
    Session(String),
    /// A message of a session, in a new one: the user went back.
    Message {
        /// The session.
        session: String,
        /// The last message of it that still holds.
        message: String,
    },
}

/// The folders that are empty at each turn.
pub fn emptied() -> Vec<String> {
    PASSING.map(|name| format!("{HOME}/{name}")).into()
}

/// The second wall: runs one command of the agent, given as its first argument, where the login is not.
///
/// What the program is set with is not for it either, nor the door where other sessions of the program speak to it. It is
/// refused, and the command with it, on a machine that does not allow a sandbox in another.
pub fn wall(path: &str) -> String {
    format!(
        "#!/bin/bash\n\
         unset ${{!ANTHROPIC@}} ${{!CLAUDE@}}\n\
         exec /usr/bin/bwrap --unshare-pid --die-with-parent --dev-bind / / --proc /proc \
         --tmpfs /tmp/cc-socks --tmpfs {HOME} --ro-bind-try {HOME}/projects {HOME}/projects \
         --setenv HOME /home/agent --setenv PATH {path} \
         -- /bin/bash -c \"$1\"\n"
    )
}

/// The program and its environment, for the command that runs in the sandbox.
pub fn program() -> Vec<String> {
    let mut words = vec!["/usr/bin/env".into()];
    let set = [
        ("CLAUDE_CONFIG_DIR", HOME.into()),
        ("HOME", format!("{HOME}/home")),
        // No program there: what the agent leaves in its own is never run on this side of the wall.
        ("PATH", GIVEN.into()),
        ("SHELL", "/bin/bash".into()),
        ("CLAUDE_CODE_SHELL_PREFIX", format!("{GIVEN}/{WALL}")),
        ("DISABLE_UPDATES", "1".into()),
        ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1".into()),
        // One left running would keep the program from ending.
        ("CLAUDE_CODE_DISABLE_BACKGROUND_TASKS", "1".into()),
        ("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1".into()),
        ("CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS", "1".into()),
    ];
    words.extend(set.map(|(name, value)| format!("{name}={value}")));
    words.push(PROGRAM.into());
    words
}

/// What makes it speak in JSON, and keeps it from obeying the folder it works in: a repository can hold settings, hooks
/// and servers that would run with the login at hand.
pub fn bare() -> Vec<String> {
    let settings = json!({
        "disableAllHooks": true,
        "permissions": { "deny": [
            format!("Read(/{HOME}/.*)"),
            "Read(//proc/**)",
            format!("Edit(/{HOME}/**)"),
        ] },
    });
    let words = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--setting-sources",
        "user",
        "--strict-mcp-config",
        "--settings",
        &settings.to_string(),
    ];
    words.map(str::to_owned).into()
}

/// The arguments of a turn.
pub fn turn(ask: &Ask<'_>, from: &From) -> Vec<String> {
    let mut words = bare();
    let mut add = |more: &[&str]| words.extend(more.iter().map(|word| (*word).to_owned()));
    add(&[
        "--include-partial-messages",
        "--replay-user-messages",
        // The sandbox is what holds it: nobody is there to be asked.
        "--permission-mode",
        "bypassPermissions",
        "--append-system-prompt-file",
        &format!("{GIVEN}/{RULES}"),
        "--model",
        &ask.model.id,
    ]);
    let tools = if ask.shell {
        format!("Bash,{TOOLS}")
    } else {
        // It has nothing else to search with.
        format!("Glob,Grep,{TOOLS}")
    };
    add(&["--tools", &tools]);
    if !ask.effort.is_empty() {
        add(&["--effort", ask.effort]);
    }
    if !ask.lent.is_empty() {
        let servers = json!({ "mcpServers": { LENDER: { "type": "sdk", "name": LENDER } } });
        add(&["--mcp-config", &servers.to_string()]);
    }
    match from {
        From::Nothing => {}
        From::Session(session) => add(&["--resume", session]),
        From::Message { session, message } => add(&[
            "--resume",
            session,
            "--fork-session",
            "--resume-session-at",
            message,
        ]),
    }
    words
}

/// What of the user's machine the program sees: its login, and the sessions of one conversation.
pub fn kept(login: &Path, sessions: &Path) -> [(PathBuf, String); 2] {
    [
        (login.into(), HOME.into()),
        (sessions.into(), format!("{HOME}/projects")),
    ]
}
