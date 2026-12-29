//! Runs what an agent wrote away from everything: no network, no home, no other process.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Runs a shell command in this folder. Gives what it printed when it ends well, the end of its errors otherwise.
/// `shown` is one more folder it can read, at `/shown`.
pub fn run(command: &str, work: &Path, shown: Option<&Path>) -> Result<String, String> {
    let mut sealed = Command::new("bwrap");
    sealed
        .args(["--unshare-all", "--die-with-parent", "--clearenv"])
        .args(["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"])
        .args(["--ro-bind", "/usr", "/usr", "--ro-bind", "/etc", "/etc"])
        .args([
            "--symlink",
            "usr/bin",
            "/bin",
            "--symlink",
            "usr/lib",
            "/lib",
        ])
        .args(["--symlink", "usr/lib64", "/lib64"])
        .args(["--setenv", "PATH", "/usr/bin", "--setenv", "HOME", "/tmp"])
        .args(["--setenv", "PYTHONDONTWRITEBYTECODE", "1"]);
    if let Some(shown) = shown {
        sealed.arg("--ro-bind").arg(shown).arg("/shown");
    }
    sealed
        .arg("--bind")
        .arg(work)
        .args(["/work", "--chdir", "/work", "--"]);
    let ran = sealed
        .args(["timeout", "60", "bash", "-c", command])
        .output()
        .map_err(|error| error.to_string())?;
    if ran.status.success() {
        return Ok(String::from_utf8_lossy(&ran.stdout).into_owned());
    }
    let errors = String::from_utf8_lossy(&ran.stderr);
    let end: Vec<_> = errors.trim().lines().rev().take(3).collect();
    Err(end.into_iter().rev().collect::<Vec<_>>().join(" / "))
}

/// The folder of the last browser without a window that Playwright installed.
pub fn browser() -> Option<PathBuf> {
    let versions = std::env::home_dir()?
        .join(".cache/ms-playwright")
        .read_dir()
        .ok()?;
    versions
        .flatten()
        .map(|version| version.path().join("chrome-headless-shell-linux64"))
        .filter(|folder| folder.join("chrome-headless-shell").is_file())
        .max()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_works_in_its_folder_and_tells_its_errors() {
        let work = tempfile::tempdir().unwrap();
        assert_eq!(run("pwd > a; cat a", work.path(), None).unwrap(), "/work\n");
        assert!(work.path().join("a").is_file());
        assert_eq!(
            run("echo no >&2; exit 3", work.path(), None).unwrap_err(),
            "no"
        );
        assert!(run("ls /home", work.path(), None).is_err());
    }
}
