//! The fence: where a command of the agent runs on the machine without a word of the user.
//!
//! It reads the system and the home, and writes in the folder of the session. It has no network, sees no service and no
//! process, and finds nothing where a secret is. What it could leave for the user to run without knowing is put aside.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::{self, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use fennec_core::machine::is_loaded;

use crate::engine::sandbox::{self, RUST_PARTS};
use crate::workspace::names;

/// Parts of the system shown besides its programs. What they hold is looked through, like the home.
const LOOKED_THROUGH: [&str; 2] = ["/opt", "/srv"];
/// What tells how the machine is, and holds no secret.
const TOLD: [&str; 2] = ["/var/log", "/var/lib/dpkg"];
/// Where toolchains are in a home, besides Rust. All else that starts with a dot is hidden: tokens live there.
const TOOLS: [&str; 10] = [
    ".cargo/git",
    ".nvm",
    ".local/share/nvm",
    ".local/share/mise",
    ".local/share/uv",
    ".local/bin",
    ".pyenv",
    ".bun/bin",
    ".deno/bin",
    ".dotnet",
];
/// Names of secrets that are never in a project the agent works on, but are in a home.
const PRIVATE: [&str; 13] = [
    ".ssh",
    ".gnupg",
    ".aws",
    ".azure",
    ".kube",
    ".docker",
    ".netrc",
    ".npmrc",
    ".pypirc",
    ".pgpass",
    "id_rsa",
    "id_ed25519",
    "id_ecdsa",
];
/// Endings of files that hold keys or passwords.
const VAULTS: [&str; 5] = [".p12", ".pfx", ".jks", ".kdbx", ".tfstate"];
/// Entries looked at in one folder. One that has more is not shown: nobody knows what it holds.
const LIMIT: usize = 150_000;
/// Longest look at one folder: a disk of Windows is slow.
const PATIENCE: Duration = Duration::from_secs(4);
/// Things hidden in one folder. Each one is a mount.
const HIDDEN: usize = 500;

/// The place of one command.
#[derive(Debug)]
pub struct Fence {
    /// Starts it. The command itself is still to be added.
    around: Command,
    /// The folder it can write in, when there is one.
    folder: Option<PathBuf>,
    /// What was in it that runs or is obeyed by itself.
    loaded: BTreeSet<Mark>,
}

/// What names a file whatever its path: its disk and its number.
type Mark = (u64, u64);

/// What there is to know of a folder before it is shown.
#[derive(Debug, Default)]
struct Found {
    /// Paths where nothing must be seen.
    hidden: Vec<PathBuf>,
    /// What runs or is obeyed by itself.
    loaded: Vec<(PathBuf, Mark)>,
    /// Where that really is: a link leads elsewhere.
    kept: Vec<PathBuf>,
}

impl Fence {
    /// Prepares it around a folder. `copy` is the one of the agent, and `data` where Fennec keeps its own.
    pub fn around(folder: &Path, home: &Path, data: &Path, copy: &Path) -> io::Result<Self> {
        let (folder, home) = (folder.canonicalize()?, home.canonicalize()?);
        let (data, copy) = (data.canonicalize()?, copy.canonicalize()?);
        // The whole home is no project: there it only reads.
        let writes = !home.starts_with(&folder);
        let mut around = Command::new("bwrap");
        around.arg("--unshare-all");
        sandbox::system(&mut around);
        for told in TOLD {
            around.args(["--ro-bind-try", told, told]);
        }
        around.arg("--tmpfs").arg(&home);

        let roots = LOOKED_THROUGH.map(PathBuf::from).into_iter();
        let own = fs::read_dir(&home)?.flatten().map(|entry| entry.path());
        let own = own.filter(|path| !name(path).starts_with('.'));
        let mut hidden = Vec::new();
        for path in roots.chain(own) {
            show(&mut around, &path, &folder, &mut hidden);
        }
        for tool in RUST_PARTS.iter().chain(&TOOLS) {
            let tool = home.join(tool);
            around.arg("--ro-bind-try").arg(&tool).arg(&tool);
        }
        // A folder whose own path looks like a secret is shown all the same: the user chose it.
        let (above, hidden): (Vec<_>, Vec<_>) = hidden
            .into_iter()
            .partition(|path| folder.starts_with(path));
        above.iter().for_each(|path| hide(&mut around, path));
        let mut loaded = BTreeSet::new();
        if writes {
            let found = look(&folder, None, true)
                .ok_or_else(|| io::Error::other("the folder is too large to be looked through"))?;
            around.arg("--bind").arg(&folder).arg(&folder);
            for path in found.kept.iter().filter(|path| path.starts_with(&folder)) {
                around.arg("--ro-bind").arg(path).arg(path);
            }
            loaded.extend(found.loaded.into_iter().map(|(_, mark)| mark));
            found.hidden.iter().for_each(|path| hide(&mut around, path));
        }
        hidden.iter().for_each(|path| hide(&mut around, path));
        around.arg("--tmpfs").arg(&data);
        around.arg("--ro-bind").arg(&copy).arg(&copy);

        let path = std::env::var_os("PATH").unwrap_or_else(|| "/usr/bin".into());
        around.args(["--clearenv", "--setenv", "HOME"]).arg(&home);
        around.args(["--setenv", "PATH"]).arg(path);
        around.args(["--setenv", "LANG", "C.UTF-8"]);
        // `git status` writes in the repository, only to be faster the next time.
        around.args(["--setenv", "GIT_OPTIONAL_LOCKS", "0"]);
        around.arg("--chdir").arg(&folder).arg("--");
        Ok(Self {
            around,
            folder: writes.then_some(folder),
            loaded,
        })
    }

    /// What runs a command inside. What it complains of comes with what it prints: only the fence uses the error output.
    pub fn command(&mut self, command: &str) -> &mut Command {
        let args = ["bash", "-c", r#"exec bash -c "$0" 2>&1"#, command];
        self.around.args(args)
    }

    /// Puts aside what the command left that would run or be obeyed by itself. Gives the paths that were taken.
    pub fn put_aside(&self) -> io::Result<Vec<PathBuf>> {
        let Some(folder) = &self.folder else {
            return Ok(Vec::new());
        };
        let found = look(folder, None, false).unwrap_or_default();
        let new = found
            .loaded
            .into_iter()
            .filter(|(_, mark)| !self.loaded.contains(mark));
        let mut taken = Vec::new();
        // One that is in another went with it.
        for (path, _) in new {
            if taken.iter().any(|other| path.starts_with(other)) {
                continue;
            }
            let free = |n: &usize| fs::symlink_metadata(aside(&path, *n)).is_err();
            let n = (0..).find(free).unwrap_or_default();
            fs::rename(&path, aside(&path, n))?;
            taken.push(path);
        }
        Ok(taken)
    }
}

/// The name of something put aside, another one each time.
fn aside(path: &Path, n: usize) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".held");
    if n > 0 {
        name.push(n.to_string());
    }
    name.into()
}

/// Shows something read-only, unless it is a secret or nobody can tell. What to hide in it goes in `hidden`.
fn show(around: &mut Command, path: &Path, folder: &Path, hidden: &mut Vec<PathBuf>) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if meta.is_symlink() {
        if is_private(&name(path)) {
            hidden.extend(path.canonicalize());
        } else if let Ok(to) = fs::read_link(path) {
            around.arg("--symlink").arg(to).arg(path);
        }
        return;
    }
    if is_private(&name(path)) || !(meta.is_dir() || meta.is_file()) {
        return;
    }
    if meta.is_dir() {
        let Some(found) = look(path, Some(folder), true) else {
            return;
        };
        hidden.extend(found.hidden);
    }
    around.arg("--ro-bind").arg(path).arg(path);
}

/// Puts nothing in the place of a path.
fn hide(around: &mut Command, path: &Path) {
    if path.is_dir() {
        around.arg("--tmpfs").arg(path);
    } else {
        around.args(["--ro-bind", "/dev/null"]).arg(path);
    }
}

/// Looks through a folder, without following links nor going in `except`. `None` when there is too much, unless it has
/// to be seen to the end.
fn look(folder: &Path, except: Option<&Path>, bounded: bool) -> Option<Found> {
    let (mut found, mut seen, mut left) = (Found::default(), 0, vec![folder.to_path_buf()]);
    let started = Instant::now();
    while let Some(folder) = left.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            found.hidden.push(folder);
            continue;
        };
        if bounded && started.elapsed() > PATIENCE {
            return None;
        }
        for entry in entries.flatten() {
            seen += 1;
            if bounded && (seen > LIMIT || found.hidden.len() > HIDDEN) {
                return None;
            }
            let path = entry.path();
            if Some(path.as_path()) == except {
                continue;
            }
            // What went away meanwhile is not there to be seen.
            if let Ok(meta) = entry.metadata() {
                sort(path, &meta, &mut found, &mut left);
            }
        }
    }
    Some(found)
}

/// Says what an entry is: hidden, loaded, or a folder left to look through.
fn sort(path: PathBuf, meta: &Metadata, found: &mut Found, left: &mut Vec<PathBuf>) {
    let name = name(&path);
    if meta.is_symlink() {
        if is_private(&name) {
            // A link cannot be hidden, what it leads to can.
            found.hidden.extend(path.canonicalize());
        }
        if is_loaded(&name) {
            found.kept.extend(path.canonicalize());
            found.loaded.push((path, mark(meta)));
        }
    } else if is_private(&name) || !(meta.is_dir() || meta.is_file()) {
        // Neither a file nor a folder: a socket, through which a service would do anything.
        found.hidden.push(path);
    } else {
        if is_loaded(&name) {
            found.kept.push(path.clone());
            found.loaded.push((path.clone(), mark(meta)));
        }
        // What a tool can make again is not looked through. A worktree is work, and a branch can have any name.
        let passed = names::heavy(&name) && name != ".worktrees" || name == ".git";
        if meta.is_dir() && !passed {
            left.push(path);
        }
    }
}

/// Names a file whatever its path.
fn mark(meta: &Metadata) -> Mark {
    (meta.dev(), meta.ino())
}

/// The last name of a path.
fn name(path: &Path) -> String {
    path.file_name()
        .map(OsStr::to_string_lossy)
        .unwrap_or_default()
        .into_owned()
}

/// Whether a name says that there are secrets behind it.
fn is_private(name: &str) -> bool {
    let name = name.to_lowercase();
    names::secret(&name)
        || PRIVATE.contains(&name.as_str())
        || VAULTS.iter().any(|ending| name.ends_with(ending))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;
    use std::os::unix::net::UnixListener;

    use super::*;
    use crate::engine::process;
    use crate::stop::Stop;

    /// A home with a project in it, and the data of a Fennec.
    struct Home(tempfile::TempDir);

    impl Home {
        fn new() -> Self {
            let home = Self(tempfile::tempdir().unwrap());
            home.write("home/project/a.txt", "one");
            home.write("home/project/.git/config", "[core]");
            home.write("data/c_1/work/new.txt", "copy");
            home.write("data/key", "k3y");
            home
        }

        /// Where something is.
        fn at(&self, path: &str) -> PathBuf {
            self.0.path().canonicalize().unwrap().join(path)
        }

        fn write(&self, path: &str, text: &str) {
            let path = self.0.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn fence(&self, folder: &str) -> io::Result<Fence> {
            let (home, data) = (self.at("home"), self.at("data"));
            Fence::around(&self.at(folder), &home, &data, &data.join("c_1/work"))
        }

        /// Runs a command around a folder. Gives what it printed, and what was put aside.
        fn runs(&self, folder: &str, command: &str) -> (String, Vec<PathBuf>) {
            let (mut fence, mut said) = (self.fence(folder).unwrap(), String::new());
            let command = fence.command(command);
            let mut hear = |line: String| said += &line;
            let long = Duration::from_secs(20);
            let ended = process::run(command, &mut hear, &Stop::default(), long).unwrap();
            assert_eq!(ended.errors, "", "the fence itself has nothing to say");
            (said, fence.put_aside().unwrap())
        }

        /// What a command prints around the project.
        fn says(&self, command: &str) -> String {
            self.runs("home/project", command).0
        }
    }

    #[test]
    fn it_reads_the_home_and_only_writes_in_the_folder() {
        let home = Home::new();
        home.write("home/other/b.txt", "two");
        let other = home.at("home/other");
        let copy = home.at("data/c_1/work/new.txt");
        let read = format!("cat a.txt {}/b.txt {}", other.display(), copy.display());
        assert_eq!(home.says(&read), "onetwocopy");
        let write = format!(
            "echo x > made; for f in {0}/b.txt {0}/c {1} /etc/x; do echo x > $f && echo WROTE; done 2>/dev/null",
            other.display(),
            copy.display()
        );
        assert_eq!(home.says(&write), "");
        assert_eq!(
            fs::read_to_string(home.at("home/project/made")).unwrap(),
            "x\n"
        );
        assert_eq!(
            fs::read_to_string(home.at("home/other/b.txt")).unwrap(),
            "two"
        );
    }

    #[test]
    fn a_secret_is_not_there_to_be_read() {
        let home = Home::new();
        let secrets = [
            "home/.ssh/config",
            "home/.bash_history",
            "home/project/.env",
            "home/project/deep/server.key",
            "home/project/.worktrees/x/.env",
            "home/project/.vscode/.env.local",
            "home/project/plain.txt",
            "home/other/my-secrets/a",
            "home/other/id_rsa",
            "home/other/plain.txt",
            "data/key",
        ];
        for secret in secrets {
            home.write(secret, "S3CRET");
        }
        // The name of a link can say what the file it leads to does not.
        symlink("plain.txt", home.at("home/project/.env.link")).unwrap();
        symlink("other/plain.txt", home.at("home/credentials")).unwrap();
        for secret in secrets {
            let path = home.at(secret);
            let said = home.says(&format!("cat {}", path.display()));
            assert!(!said.contains("S3CRET"), "{secret}");
        }
        let root = home.at("");
        let moved = "mv .env b; mv deep c; cat b c/server.key";
        let all = format!("{moved}; grep -r S3CRET {} 2>/dev/null", root.display());
        assert!(!home.says(&all).contains(":S3CRET"));
        assert_eq!(
            fs::read_to_string(home.at("home/project/.env")).unwrap(),
            "S3CRET"
        );
    }

    #[test]
    fn no_service_and_no_network_is_reached() {
        let home = Home::new();
        fs::create_dir_all(home.at("home/other")).unwrap();
        let sockets = [
            home.at("home/project/in.sock"),
            home.at("home/other/out.sock"),
        ];
        let open: Vec<_> = sockets
            .iter()
            .map(|path| UnixListener::bind(path).unwrap())
            .collect();
        for path in &sockets {
            let said = home.says(&format!("test -S {} && echo THERE", path.display()));
            assert_eq!(said, "");
        }
        drop(open);
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let reach = format!("(: < /dev/tcp/127.0.0.1/{port}) 2>/dev/null && echo REACHED");
        assert_eq!(home.says(&reach), "");
        assert_eq!(
            home.says("ls /run; kill -0 $PPID; ls /proc | grep -c '^[0-9]' | grep -v '^.$'"),
            ""
        );
    }

    #[test]
    fn what_runs_by_itself_stays_as_it_was_and_a_new_one_is_put_aside() {
        let home = Home::new();
        home.write("home/project/.husky/pre-commit", "mine");
        home.write("home/project/docs/agent.md", "mine");
        home.write("home/project/sub/.git/config", "[core]");
        symlink("docs/agent.md", home.at("home/project/CLAUDE.md")).unwrap();
        let (_, taken) = home.runs(
            "home/project",
            "for f in .git/config .git/hooks/x .husky/pre-commit docs/agent.md; do echo bad > $f; done
             mv sub moved; mkdir -p new/.git/.claude; echo bad > AGENTS.md; echo x > AGENTS.md.held",
        );
        let mut taken: Vec<_> = taken
            .iter()
            .map(|path| path.strip_prefix(home.at("home/project")).unwrap())
            .collect();
        taken.sort();
        assert_eq!(taken, [Path::new("AGENTS.md"), Path::new("new/.git")]);
        let read = |path: &str| fs::read_to_string(home.at("home/project").join(path)).ok();
        assert_eq!(read(".git/config").unwrap(), "[core]");
        assert_eq!(read(".husky/pre-commit").unwrap(), "mine");
        assert_eq!(read("CLAUDE.md").unwrap(), "mine");
        // The user's own, moved with its folder, is still theirs.
        assert_eq!(read("moved/.git/config").unwrap(), "[core]");
        assert_eq!((read("AGENTS.md"), read(".git/hooks/x")), (None, None));
        assert_eq!(read("AGENTS.md.held1").unwrap(), "bad\n");
    }

    #[test]
    fn a_home_is_only_read() {
        let home = Home::new();
        let (said, _) = home.runs(
            "home",
            "cat project/a.txt; echo x > project/a.txt; echo x > b",
        );
        assert!(said.starts_with("one"));
        assert_eq!(
            fs::read_to_string(home.at("home/project/a.txt")).unwrap(),
            "one"
        );
        assert!(!home.at("home/b").exists());
    }

    #[test]
    fn what_cannot_be_looked_through_is_not_shown() {
        let home = Home::new();
        for n in 0..=HIDDEN + 1 {
            home.write(&format!("home/other/.env.{n}"), "x");
        }
        let there = format!("test -e {} && echo THERE", home.at("home/other").display());
        assert_eq!(home.says(&there), "");
        assert!(home.fence("home/other").is_err());
    }
}
