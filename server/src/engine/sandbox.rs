//! The sandbox everything the agent runs lives in: the system, the toolchains and one folder.
//!
//! It never sees the user's home. The network stays open: the engine needs the local model.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use fennec_core::handed;
use tempfile::TempDir;

use crate::workspace::copies::THROWAWAY;

/// The user's home inside the sandbox: an empty one.
const HOME: &str = "/home/agent";
/// Where the folder of the work is, inside.
pub const WORK: &str = "/work";
/// Where the engine keeps its memory, inside.
pub const MEMORY: &str = "/home/agent/engine";
/// Where the engine finds what it is given for a turn, inside.
pub const GIVEN: &str = "/opt/given";
/// Parts of the Rust installation. The root of `~/.cargo` may hold a registry token.
pub const RUST_PARTS: [&str; 3] = [".cargo/bin", REGISTRY, ".rustup"];
/// The crates cargo fetched.
const REGISTRY: &str = ".cargo/registry";
/// Where the ones of the user are shown, inside.
const CRATES: &str = "/opt/crates";
/// Runs before anything else when there are some: cargo can then fetch more, without writing among the user's.
// ponytail: what is fetched is fetched again at the next turn. Keep it with the conversation if that gets slow.
const SEED: &str = include_str!("../../assets/crates.sh");
/// Drives a browser from the sandbox. Kept in JavaScript: so are Playwright and the steps the agent writes.
const LOOK: &str = include_str!("../../assets/look.js");

/// Builds the sandbox for one machine.
#[derive(Debug)]
pub struct Sandbox {
    /// What is shown read-only: where it is here, where it goes there.
    mounts: Vec<(PathBuf, String)>,
    /// Where programs are looked for, inside.
    path: String,
    /// The user has crates to share.
    has_crates: bool,
    /// A browser is there to look at pages.
    has_browser: bool,
    /// Holds `look`, written out for the time of this process.
    _look: Option<TempDir>,
}

/// What an engine has for a turn, besides the folder of the work: where it is here, where it goes there.
#[derive(Debug, Clone, Copy, Default)]
pub struct Mounts<'a> {
    /// What it writes in. What runs inside does as it likes there, links included: nothing outside may write there.
    pub kept: &'a [(PathBuf, String)],
    /// Folders inside that start empty and go with the turn.
    pub emptied: &'a [String],
    /// What it only reads.
    pub shown: &'a [(PathBuf, String)],
    /// Nothing can take the place of the folders of the system, `/bin` for one: a program in there holds a login, and
    /// what the agent puts there would run on its side of the wall.
    pub sealed: bool,
}

impl Sandbox {
    /// Finds the toolchains and the browser installed in this home.
    pub fn new(home: &Path) -> io::Result<Self> {
        let mut mounts = Vec::new();
        let mut path = Vec::new();
        if let Some(node) = latest(&home.join(".local/share/nvm"), |path| {
            path.join("bin/node").exists()
        }) {
            mounts.push((node, "/opt/node".into()));
            path.push("/opt/node/bin".to_owned());
        }
        for part in RUST_PARTS.iter().filter(|part| home.join(part).is_dir()) {
            let inside = if *part == REGISTRY {
                CRATES.into()
            } else {
                format!("{HOME}/{part}")
            };
            mounts.push((home.join(part), inside));
        }
        path.push(format!("{HOME}/.cargo/bin"));
        let look = browser(home).map(|(shell, driver)| -> io::Result<TempDir> {
            let folder = write_look()?;
            mounts.push((shell, "/opt/browser".into()));
            mounts.push((driver, "/opt/look/node_modules/playwright-core".into()));
            mounts.push((folder.path().join("look"), "/opt/look/bin/look".into()));
            path.push("/opt/look/bin".into());
            Ok(folder)
        });
        path.extend(["/usr/bin".into(), "/bin".into()]);
        Ok(Self {
            mounts,
            path: path.join(":"),
            has_crates: home.join(REGISTRY).is_dir(),
            has_browser: look.is_some(),
            _look: look.transpose()?,
        })
    }

    /// Shows one more file or folder, read-only.
    pub fn show(&mut self, here: &Path, inside: &str) {
        self.mounts.push((here.into(), inside.into()));
    }

    /// Where programs are looked for, inside.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Whether `look` works inside.
    pub fn has_browser(&self) -> bool {
        self.has_browser
    }

    /// A command that will run inside, in `/work`. Add the program and its arguments to it.
    pub fn command(&self, work: &Path, mounts: Mounts<'_>) -> Command {
        let mut command = Command::new("bwrap");
        command.args(["--unshare-pid", "--unshare-ipc"]);
        system(&mut command);
        command.args(["--tmpfs", HOME]);
        if let Ok(names) = std::fs::canonicalize("/etc/resolv.conf") {
            command.arg("--ro-bind-try").arg(&names).arg(&names);
        }
        for (here, inside) in &self.mounts {
            command.arg("--ro-bind").arg(here).arg(inside);
        }
        command.arg("--bind").arg(work).arg(WORK).arg("--clearenv");
        for (here, inside) in mounts.kept {
            command.arg("--bind").arg(here).arg(inside);
        }
        for inside in mounts.emptied {
            command.arg("--tmpfs").arg(inside);
        }
        for (here, inside) in mounts.shown {
            command.arg("--ro-bind").arg(here).arg(inside);
        }
        if mounts.sealed {
            // The root alone: what is mounted under it stays as it is.
            command.args(["--remount-ro", "/"]);
        }
        command
            .args([
                "--setenv", "HOME", HOME, "--setenv", "LANG", "C.UTF-8", "--setenv", "PATH",
                &self.path,
            ])
            .args([
                "--setenv",
                "LOOK_BROWSER",
                "/opt/browser/chrome-headless-shell",
            ])
            .args(["--setenv", "CRATES", CRATES, "--chdir", WORK, "--"]);
        if self.has_crates {
            command.args(["sh", "-c", SEED, "sh"]);
        }
        command
    }
}

/// Shows the programs and the settings of the system, read-only, to what ends with the thread that starts it.
pub fn system(command: &mut Command) {
    command
        .args(["--die-with-parent", "--new-session"])
        .args([
            "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--tmpfs", "/run",
        ])
        .args(["--ro-bind", "/usr", "/usr", "--ro-bind", "/etc", "/etc"])
        .args([
            "--symlink",
            "usr/bin",
            "/bin",
            "--symlink",
            "usr/sbin",
            "/sbin",
        ])
        .args([
            "--symlink",
            "usr/lib",
            "/lib",
            "--symlink",
            "usr/lib64",
            "/lib64",
        ]);
}

/// `work` itself, or a copy dropped with this value: a check must not change what it checks.
#[derive(Debug)]
pub enum View<'a> {
    /// The folder itself.
    Real(&'a Path),
    /// A copy.
    Copy {
        /// Where it is.
        copy: TempDir,
        /// Where the pictures made in it go.
        pictures: Option<&'a Path>,
    },
}

impl<'a> View<'a> {
    /// Opens a folder, or a copy of it. The copy shares its blocks when the disk can. It stands beside the folder: when
    /// Fennec is cut before it is dropped, it still goes with the conversation.
    pub fn open(work: &'a Path, throwaway: bool) -> io::Result<Self> {
        if !throwaway {
            return Ok(Self::Real(work));
        }
        let beside = work.parent().unwrap_or(work);
        let copy = tempfile::Builder::new()
            .prefix(THROWAWAY)
            .tempdir_in(beside)?;
        let done = Command::new("cp")
            .args(["-a", "--reflink=auto"])
            .arg(work.join("."))
            .arg(copy.path())
            .output()?;
        if done.status.success() {
            Ok(Self::Copy {
                copy,
                pictures: None,
            })
        } else {
            Err(io::Error::other(
                String::from_utf8_lossy(&done.stderr).trim().to_owned(),
            ))
        }
    }

    /// Where it is.
    pub fn path(&self) -> &Path {
        match self {
            Self::Real(path) => path,
            Self::Copy { copy, .. } => copy.path(),
        }
    }

    /// The pictures made in a copy go to `work` once it is dropped: what the agent shows must outlive its turn.
    pub fn keeping_pictures(mut self, work: &'a Path) -> Self {
        if let Self::Copy { pictures, .. } = &mut self {
            *pictures = Some(work);
        }
        self
    }
}

impl Drop for View<'_> {
    fn drop(&mut self) {
        if let Self::Copy {
            copy,
            pictures: Some(work),
        } = self
        {
            // A picture that is lost is no reason to lose the answer.
            let _ = keep_pictures(copy.path(), work);
        }
    }
}

/// Moves the files handed in `copy` to `work`. The agent wrote both, and this runs outside of the sandbox: a link is never
/// followed, neither to read nor to write.
fn keep_pictures(copy: &Path, work: &Path) -> io::Result<()> {
    let [from, to] = [copy, work].map(|root| root.join(handed::FOLDER));
    if !from.symlink_metadata()?.is_dir() {
        return Ok(());
    }
    match to.symlink_metadata() {
        Ok(found) if !found.is_dir() => return Ok(()),
        Ok(_) => {}
        Err(_) => std::fs::create_dir(&to)?,
    }
    for entry in std::fs::read_dir(&from)?.flatten() {
        // Both are on the same disk: a rename takes the place of a link, and does not write through it.
        if entry.file_type()?.is_file() {
            std::fs::rename(entry.path(), to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// Writes `look` where the sandbox can mount it.
fn write_look() -> io::Result<TempDir> {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::Builder::new().prefix("fennec-look-").tempdir()?;
    let path = folder.path().join("look");
    std::fs::write(&path, LOOK)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
    Ok(folder)
}

/// A browser without a window and the library that drives it: `(folder of the browser, library)`.
fn browser(home: &Path) -> Option<(PathBuf, PathBuf)> {
    let version = latest(&home.join(".cache/ms-playwright"), |path| {
        path.file_name().is_some_and(|name| {
            name.to_string_lossy()
                .starts_with("chromium_headless_shell-")
        })
    })?;
    let shell = latest(&version, |path| path.join("chrome-headless-shell").exists())?;
    let caches = entries(&home.join(".npm/_npx"));
    let drivers = caches
        .into_iter()
        .map(|path| path.join("node_modules/playwright-core"))
        .filter(|path| path.is_dir());
    let driver =
        drivers.max_by_key(|path| path.metadata().and_then(|meta| meta.modified()).ok())?;
    Some((shell, driver))
}

/// The last entry of a folder, by name, that is what is looked for.
fn latest(folder: &Path, wanted: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    entries(folder)
        .into_iter()
        .filter(|path| wanted(path))
        .max()
}

/// Entries of a folder, none when it does not exist.
fn entries(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::engine::process;
    use crate::stop::Stop;
    use crate::workspace::tree;

    #[test]
    fn a_copy_stands_beside_the_original_and_is_dropped() {
        let root = tempfile::tempdir().unwrap();
        let work = root.path().join("work");
        std::fs::create_dir(&work).unwrap();
        std::fs::write(work.join("a"), "1").unwrap();
        let copy = View::open(&work, true).unwrap();
        let place = copy.path().to_path_buf();
        assert_eq!(place.parent(), work.parent());
        std::fs::write(place.join("a"), "2").unwrap();
        drop(copy);
        assert!(!place.exists());
        assert_eq!(std::fs::read_to_string(work.join("a")).unwrap(), "1");
        assert_eq!(View::open(&work, false).unwrap().path(), work);
        assert!(View::open(Path::new("/no/such/folder"), true).is_err());
    }

    #[test]
    fn the_pictures_of_a_copy_are_kept_and_no_link_leads_out_of_it() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let (work, home) = (root.path().join("work"), root.path().join("home"));
        for folder in [&work, &home] {
            std::fs::create_dir(folder).unwrap();
        }
        std::fs::write(home.join("private"), "mine").unwrap();
        let turn = |does: &dyn Fn(&Path)| {
            let view = View::open(&work, true).unwrap().keeping_pictures(&work);
            does(view.path());
        };
        let read = |path: &Path| std::fs::read_to_string(path).unwrap();
        turn(&|copy| {
            std::fs::create_dir(copy.join(".fennec")).unwrap();
            std::fs::write(copy.join(".fennec/a.png"), "a").unwrap();
            std::fs::write(copy.join("b"), "b").unwrap();
            symlink(home.join("private"), copy.join(".fennec/c.png")).unwrap();
        });
        let kept = work.join(".fennec");
        assert_eq!(read(&kept.join("a.png")), "a");
        assert!(!work.join("b").exists() && kept.join("c.png").symlink_metadata().is_err());

        // A link left there by an earlier turn is replaced, never written through.
        symlink(home.join("private"), kept.join("d.png")).unwrap();
        turn(&|copy| {
            std::fs::remove_file(copy.join(".fennec/d.png")).unwrap();
            std::fs::write(copy.join(".fennec/d.png"), "d").unwrap();
        });
        assert_eq!(
            (read(&kept.join("d.png")), read(&home.join("private"))),
            ("d".into(), "mine".into())
        );

        // The folder itself is a link: on either side, nothing moves.
        turn(&|copy| {
            std::fs::remove_dir_all(copy.join(".fennec")).unwrap();
            symlink(&home, copy.join(".fennec")).unwrap();
        });
        assert!(!kept.join("private").exists());
        std::fs::remove_dir_all(&kept).unwrap();
        symlink(&home, &kept).unwrap();
        turn(&|copy| {
            std::fs::remove_file(copy.join(".fennec")).unwrap();
            std::fs::create_dir(copy.join(".fennec")).unwrap();
            std::fs::write(copy.join(".fennec/private"), "theirs").unwrap();
        });
        assert_eq!(read(&home.join("private")), "mine");
    }

    #[test]
    fn what_is_left_running_ends_with_the_program() {
        let (home, work) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut command = Sandbox::new(home.path())
            .unwrap()
            .command(work.path(), Mounts::default());
        command.args(["bash", "-c", "sleep 60 & echo done"]);
        let (started, mut said) = (Instant::now(), String::new());
        let long = Duration::from_secs(30);
        let ended = process::run(
            &mut command,
            &mut |line| said += &line,
            &Stop::default(),
            long,
        );
        assert_eq!((ended.unwrap().code, said.as_str()), (Some(0), "done\n"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn cargo_writes_beside_the_crates_of_the_user_never_among_them() {
        let (home, work) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let registry = home.path().join(REGISTRY);
        for (path, text) in [
            ("cache/one/a 1.crate", "a"),
            ("src/one/a 1/lib.rs", "a"),
            ("index/one/.cache/a", "a"),
        ] {
            let path = registry.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let does = "cd ~/.cargo/registry && cat 'cache/one/a 1.crate' 'src/one/a 1/lib.rs' index/one/.cache/a && \
                    echo b > cache/one/b.crate && mkdir src/one/b && echo b > index/one/.cache/b && \
                    ! (echo b > 'cache/one/a 1.crate') 2>/dev/null && echo \"$1\"";
        let mut command = Sandbox::new(home.path())
            .unwrap()
            .command(work.path(), Mounts::default());
        command.args(["bash", "-c", does, "bash", "two words"]);
        let mut said = String::new();
        let ended = process::run(
            &mut command,
            &mut |line| said += &line,
            &Stop::default(),
            Duration::from_secs(30),
        );
        assert_eq!(
            (ended.unwrap().code, said.as_str()),
            (Some(0), "aaatwo words\n")
        );
        assert_eq!(tree::files(&registry).len(), 3);
        let kept = std::fs::read_to_string(registry.join("cache/one/a 1.crate"));
        assert_eq!(kept.unwrap(), "a");
    }

    #[test]
    fn the_home_of_the_user_is_never_shown() {
        let home = tempfile::tempdir().unwrap();
        for part in RUST_PARTS {
            std::fs::create_dir_all(home.path().join(part)).unwrap();
        }
        std::fs::write(home.path().join(".cargo/credentials"), "x").unwrap();
        let sandbox = Sandbox::new(home.path()).unwrap();
        let command = sandbox.command(Path::new("/w"), Mounts::default());
        let shown: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        let root = home.path().to_string_lossy().into_owned();
        assert!(!shown.contains(&root) && !shown.contains(&format!("{root}/.cargo")));
        assert!(shown.contains(&format!("{root}/.cargo/bin")) && !sandbox.has_browser());
    }
}
