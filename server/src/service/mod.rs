//! Fennec as a service of the user's session: `fennec service <word>`, on top of `systemctl --user`.

mod unit;

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::config;

/// The name systemd knows it by.
const NAME: &str = "fennec";
/// What `status` answers when it does not run, as `systemctl is-active` does.
const STOPPED: u8 = 3;
/// What `status` answers when there is no service, as `systemctl is-active` does.
const MISSING: u8 = 4;

/// What can be asked of the service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Run it.
    Start,
    /// End it, until the next login.
    Stop,
    /// Say whether it is there, whether it runs and where.
    Status,
    /// End it and run it again.
    Restart,
    /// Write its unit when there is none, and run it now and at each login.
    Install,
    /// End it and remove its unit, nothing else.
    Uninstall,
}

impl Action {
    /// The action of a word of the command line.
    pub fn named(word: &str) -> Option<Self> {
        Some(match word {
            "start" => Self::Start,
            "stop" => Self::Stop,
            "status" => Self::Status,
            "restart" => Self::Restart,
            "install" => Self::Install,
            "uninstall" => Self::Uninstall,
            _ => return None,
        })
    }
}

/// Does it, and says what was done or why it was not.
pub fn run(action: Action) -> ExitCode {
    match done(action) {
        Ok((said, code)) => {
            println!("{said}");
            code.into()
        }
        Err(why) => {
            eprintln!("fennec: {why}");
            ExitCode::FAILURE
        }
    }
}

/// What to say, and the exit code.
fn done(action: Action) -> Result<(String, u8), String> {
    need_session()?;
    let file = unit_file()?;
    let said = match action {
        Action::Status => return status(&file),
        Action::Install => install(&file)?,
        Action::Uninstall => uninstall(&file)?,
        Action::Start => control(&file, "start", "started")?,
        Action::Stop => control(&file, "stop", "stopped")?,
        Action::Restart => control(&file, "restart", "restarted")?,
    };
    Ok((said, 0))
}

/// Refuses where there is no systemd to ask: macOS, a container, a session without it.
fn need_session() -> Result<(), String> {
    let asked = systemctl(&["show-environment"]).output();
    let why = match asked {
        Ok(answer) if answer.status.success() => return Ok(()),
        Ok(answer) => String::from_utf8_lossy(&answer.stderr).trim().to_owned(),
        Err(error) => format!("systemctl: {error}"),
    };
    Err(format!(
        "the service needs a systemd user session, and there is none here: run `fennec serve` instead ({why})"
    ))
}

/// Where the unit of the user is. `install.sh` looks at the same place.
fn unit_file() -> Result<PathBuf, String> {
    let given = std::env::var_os("XDG_CONFIG_HOME").filter(|folder| !folder.is_empty());
    let config = match given {
        Some(folder) => PathBuf::from(folder),
        None => std::env::home_dir()
            .ok_or("no home directory")?
            .join(".config"),
    };
    Ok(config.join("systemd/user/fennec.service"))
}

/// Starts, stops or restarts what is installed.
fn control(file: &Path, verb: &str, said: &str) -> Result<String, String> {
    need_unit(file)?;
    ask(&[verb, NAME])?;
    Ok(said.into())
}

/// Writes the unit and starts it. One that exists is the user's: it is left as it is.
fn install(file: &Path) -> Result<String, String> {
    if file.exists() {
        return Ok(format!(
            "already installed, {} is left as it is: `fennec service start` runs it",
            file.display()
        ));
    }
    let text = wanted()?;
    let written = || {
        std::fs::create_dir_all(file.parent().unwrap_or(file))?;
        // Never over a file that came in the meantime.
        let mut unit = OpenOptions::new().write(true).create_new(true).open(file)?;
        unit.write_all(text.as_bytes())
    };
    written().map_err(|error| format!("could not write {}: {error}", file.display()))?;
    ask(&["daemon-reload"])
        .and_then(|()| ask(&["enable", "--now", NAME]))
        .map_err(|why| {
            format!(
                "{why}. {} is written: to try again, `fennec service uninstall` first",
                file.display()
            )
        })?;
    Ok("installed: fennec runs now and at each login".into())
}

/// Stops the service and removes its unit, unless the user made it theirs.
fn uninstall(file: &Path) -> Result<String, String> {
    need_unit(file)?;
    let shown = file.display();
    let held = std::fs::read_to_string(file)
        .map_err(|error| format!("could not read {shown}: {error}"))?;
    if !unit::is_ours(&held) {
        return Err(format!(
            "{shown} was written or changed by hand: nothing is stopped nor removed. \
             To do it yourself: `systemctl --user disable --now {NAME}`, then delete that file"
        ));
    }
    ask(&["disable", "--now", NAME])?;
    std::fs::remove_file(file).map_err(|error| format!("could not remove {shown}: {error}"))?;
    ask(&["daemon-reload"])?;
    let mut said = format!("uninstalled: {shown} is removed, your data and the program stay");
    // The binary or the `PATH` may have been set by hand, which cannot be told: the user can put them back.
    if wanted().ok().as_ref() != Some(&held) {
        said += &format!("\nit held:\n{held}");
    }
    let changes = file.with_extension("service.d");
    if changes.exists() {
        said += &format!("\nyour own settings stay in {}", changes.display());
    }
    Ok(said)
}

/// Whether it is installed, whether it runs, and where.
fn status(file: &Path) -> Result<(String, u8), String> {
    let asked = systemctl(&["show", NAME, "--property=ActiveState,MainPID"]).output();
    let answer = asked.map_err(|error| format!("systemctl: {error}"))?;
    if !answer.status.success() {
        let why = String::from_utf8_lossy(&answer.stderr);
        return Err(format!("systemctl --user show: {}", why.trim()));
    }
    let told = String::from_utf8_lossy(&answer.stdout);
    let value = |name: &str| {
        let mut lines = told.lines().filter_map(|line| line.split_once('='));
        lines.find(|(key, _)| *key == name).map_or("", |(_, v)| v)
    };
    Ok(match value("ActiveState") {
        "active" => (
            port(value("MainPID")).map_or("running".into(), |port| {
                format!("running at http://127.0.0.1:{port}")
            }),
            0,
        ),
        _ if !file.exists() => (
            "not installed: `fennec service install` does it".into(),
            MISSING,
        ),
        state => (format!("installed, not running ({state})"), STOPPED),
    })
}

/// The port of the Fennec that runs. Its own environment says it: the unit, its additions and the session can all set it.
fn port(pid: &str) -> Option<u16> {
    let pid: u32 = pid.parse().ok()?;
    let environment = std::fs::read(format!("/proc/{pid}/environ")).ok()?;
    let mut given = environment.split(|byte| *byte == 0);
    let given = given.find_map(|one| one.strip_prefix(b"FENNEC_PORT="));
    let port = given.map_or(Some(config::PORT), |port| std::str::from_utf8(port).ok());
    port?.parse().ok()
}

/// The unit for this binary and the `PATH` of this shell.
fn wanted() -> Result<String, String> {
    let binary =
        std::env::current_exe().map_err(|error| format!("could not find this program: {error}"))?;
    let binary = lasting(binary);
    let binary = binary
        .to_str()
        .ok_or_else(|| format!("{} is not text", binary.display()))?;
    let path = std::env::var("PATH").map_err(|error| format!("PATH: {error}"))?;
    unit::text(binary, &path)
}

/// The same binary, by a path that an update keeps.
///
/// mise puts each version in `installs/TOOL/VERSION` and removes the old ones: its link `latest` stays.
fn lasting(binary: PathBuf) -> PathBuf {
    let latest = || {
        let version = binary.parent()?;
        let tool = version.parent()?;
        let installs = tool.parent()?.file_name()? == "installs";
        let link = tool.join("latest").join(binary.file_name()?);
        // A version the user holds back is not the latest: it stays as it is.
        (installs && link.canonicalize().ok()? == binary).then_some(link)
    };
    latest().unwrap_or(binary)
}

/// Refuses when there is no unit to act on.
fn need_unit(file: &Path) -> Result<(), String> {
    let missing = "the service is not installed: `fennec service install` does it";
    file.exists().then_some(()).ok_or_else(|| missing.into())
}

/// Asks systemd for a change. What it says goes straight to the user.
fn ask(words: &[&str]) -> Result<(), String> {
    let asked = format!("systemctl --user {}", words.join(" "));
    match systemctl(words).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{asked} failed ({status})")),
        Err(error) => Err(format!("{asked}: {error}")),
    }
}

/// `systemctl`, for the session of the user.
fn systemctl(words: &[&str]) -> Command {
    let mut command = Command::new("systemctl");
    command.arg("--user").args(words);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_version_of_mise_is_named_by_its_link() {
        let root = tempfile::tempdir().unwrap();
        let tool = root.path().canonicalize().unwrap().join("installs/fennec");
        for version in ["1.0", "1.1"] {
            std::fs::create_dir_all(tool.join(version)).unwrap();
            std::fs::write(tool.join(version).join("fennec"), "").unwrap();
        }
        std::os::unix::fs::symlink("1.1", tool.join("latest")).unwrap();
        assert_eq!(lasting(tool.join("1.1/fennec")), tool.join("latest/fennec"));
        for kept in [tool.join("1.0/fennec"), "/home/me/bin/fennec".into()] {
            assert_eq!(lasting(kept.clone()), kept);
        }
    }
}
