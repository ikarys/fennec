//! The user's own repository: what a commit there would hold, and making it. Never anything else, never a push.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use fennec_core::view::approval::Git;
use rustix::fs::{Access, access};

use crate::engine::process::{self, Ended};
use crate::stop::Stop;

/// Longest question asked of git.
const QUICK: Duration = Duration::from_secs(30);
/// Longest commit: the user's own checks run with it.
const COMMIT: Duration = Duration::from_secs(300);
/// Asks what changed, one file per entry.
const STATUS: [&str; 5] = [
    "status",
    "--porcelain=v1",
    "-z",
    "--no-renames",
    "--untracked-files=all",
];
/// Last commit messages shown to who writes the next one.
const LOG: &str = "-8";
/// New commits shown to who wakes up for them.
const RECENT: &str = "-20";
/// Commits looked at to find the ones that were never sent.
const UNSENT: &str = "--max-count=500";
/// What an operation cut half-way leaves in a repository, and its name.
const UNFINISHED: [(&str, &str); 5] = [
    ("MERGE_HEAD", "merge"),
    ("CHERRY_PICK_HEAD", "cherry-pick"),
    ("REVERT_HEAD", "revert"),
    ("rebase-merge", "rebase"),
    ("rebase-apply", "rebase"),
];

/// A folder of the user that is in a repository.
#[derive(Debug, Clone)]
pub struct Repository {
    /// The folder.
    folder: PathBuf,
    /// Where it is in the repository, "" at its root, else ended by `/`.
    prefix: String,
}

impl Repository {
    /// The repository a folder is in, if any.
    pub fn of(folder: &Path) -> Option<Self> {
        let mut found = Self {
            folder: folder.into(),
            prefix: String::new(),
        };
        found.prefix = found
            .ask(&["rev-parse", "--show-prefix"])?
            .trim_end_matches('\n')
            .into();
        Some(found)
    }

    /// The folder that holds all of it.
    pub fn root(&self) -> Option<PathBuf> {
        let root = self.ask(&["rev-parse", "--show-toplevel"])?;
        Some(root.trim_end_matches('\n').into())
    }

    /// Its branch, and why it takes no commit now.
    pub fn state(&self) -> Git {
        let branch = self
            .ask(&["symbolic-ref", "--short", "-q", "HEAD"])
            .unwrap_or_default()
            .trim()
            .to_owned();
        let pending = UNFINISHED
            .into_iter()
            .find(|(mark, _)| self.git_path(mark).is_some_and(|path| path.exists()));
        let refusal = match pending {
            Some((_, name)) => format!("A {name} is not finished in this repository"),
            None if branch.is_empty() => "No branch is checked out in this repository".into(),
            None => String::new(),
        };
        Git { branch, refusal }
    }

    /// Which of these files differ from the last commit. The ones git ignores never do.
    pub fn changed(&self, paths: &[String]) -> io::Result<Vec<String>> {
        let listed = self.must(&STATUS, paths, &Stop::default(), QUICK)?;
        Ok(self.own(&listed).map(|(_, path)| path).collect())
    }

    /// Which of these files the last commit holds as they are: git can give them back. None when it cannot tell.
    pub fn kept(&self, paths: &[String]) -> BTreeSet<String> {
        let known = self.must(&["ls-files", "-z"], paths, &Stop::default(), QUICK);
        let (Ok(known), Ok(changed)) = (known, self.changed(paths)) else {
            return BTreeSet::new();
        };
        let known = known.split('\0').filter(|path| !path.is_empty());
        known
            .map(String::from)
            .filter(|path| !changed.contains(path))
            .collect()
    }

    /// Which of these files git ignores.
    pub fn ignored(&self, paths: &[String]) -> Vec<String> {
        let options = [&STATUS[..], &["--ignored"]].concat();
        let listed = self
            .must(&options, paths, &Stop::default(), QUICK)
            .unwrap_or_default();
        self.own(&listed)
            .filter(|(state, _)| *state == "!!")
            .map(|(_, path)| path)
            .collect()
    }

    /// Which of these files git would ignore, there or not. `rules` are the ones of a `.gitignore` that is still to be put
    /// at the root, read on top of those of the user: only their patterns count, nothing in them runs.
    pub fn would_ignore(&self, paths: &[String], rules: Option<&Path>) -> BTreeSet<String> {
        let mut found = self.matched(&[], paths);
        if let Some(rules) = rules.filter(|_| self.prefix.is_empty()) {
            let rules = format!("core.excludesFile={}", rules.display());
            found.extend(self.matched(&["-c", &rules], paths));
        }
        found
    }

    /// The files that match what git ignores, with these settings. None when git cannot tell.
    fn matched(&self, settings: &[&str], paths: &[String]) -> BTreeSet<String> {
        // It refuses to be told that paths are literal: from here, none of them looks like anything else.
        let listed: String = paths.iter().map(|path| format!("./{path}\0")).collect();
        let Ok((input, mut words)) = io::pipe() else {
            return BTreeSet::new();
        };
        // Apart: a long list does not fit in the pipe before git reads it. Git that left reads no more.
        thread::spawn(move || words.write_all(listed.as_bytes()));
        let mut command = self.command(&[settings, &["check-ignore", "--stdin", "-z"]].concat());
        command.env_remove("GIT_LITERAL_PATHSPECS");
        let mut printed = String::new();
        let mut hear = |line: String| printed.push_str(&line);
        let ended = process::run_with(
            &mut command,
            input.into(),
            &mut hear,
            &Stop::default(),
            QUICK,
        );
        if ended.is_err() {
            return BTreeSet::new();
        }
        let found = printed
            .split('\0')
            .filter_map(|path| path.strip_prefix("./"));
        found.map(Into::into).collect()
    }

    /// The state and the path, seen from the folder, of each file git speaks of.
    fn own<'a>(&self, listed: &'a str) -> impl Iterator<Item = (&'a str, String)> {
        listed.split('\0').filter_map(|entry| {
            Some((
                entry.get(..2)?,
                entry.get(3..)?.strip_prefix(&self.prefix)?.to_owned(),
            ))
        })
    }

    /// Commits these files and nothing else: what the user staged stays staged. Returns the short name of the commit.
    ///
    /// When it is refused, by a check of the user for example, the files stay as they are, not committed.
    pub fn commit(&self, paths: &[String], message: &str, stop: &Stop) -> io::Result<String> {
        let message = format!("--message={message}");
        let before = self.head();
        let made = self.must(&["add"], paths, stop, QUICK).and_then(|_| {
            self.must(
                &["commit", "--quiet", "--only", &message],
                paths,
                stop,
                COMMIT,
            )
        });
        // What runs after a commit can be cut short: the commit is there all the same.
        if let Err(error) = made
            && self.head() == before
        {
            // Best effort: the refusal is what matters to the user.
            let _ = self.run(&["reset", "--quiet"], paths, &Stop::default(), QUICK);
            return Err(error);
        }
        Ok(self
            .ask(&["rev-parse", "--short", "HEAD"])
            .unwrap_or_default()
            .trim()
            .to_owned())
    }

    /// Takes back the last commit, when it is this one and nobody else can have it: these files stay as they are, and are
    /// no longer staged.
    pub fn take_back(&self, commit: &str, paths: &[String]) -> io::Result<()> {
        let refuse = |why: &str| Err(io::Error::other(why.to_owned()));
        let refusal = self.state().refusal;
        if !refusal.is_empty() {
            return refuse(&refusal);
        }
        if commit.is_empty() || !self.head().starts_with(commit) {
            return refuse("There are commits after this one");
        }
        if self.parent().is_empty() {
            return refuse("It is the first commit of this repository");
        }
        // When git cannot tell, it may be there.
        let away = self.ask(&["branch", "--remotes", "--contains", "HEAD"]);
        if away.is_none_or(|away| !away.trim().is_empty()) {
            return refuse("This commit was pushed already: make another one that undoes it");
        }
        let quick = |options: &[&str], paths: &[String]| {
            self.must(options, paths, &Stop::default(), QUICK)
                .map(|_| ())
        };
        quick(&["reset", "--soft", "HEAD~1"], &[])?;
        if paths.is_empty() {
            return Ok(());
        }
        quick(&["reset", "--quiet"], paths)
    }

    /// The command that sends the commits of this branch away, "" when there is nowhere to send them. Fennec only shows it.
    pub fn push(&self) -> String {
        let follows = ["rev-parse", "--verify", "--quiet", "@{upstream}"];
        if self.ask(&follows).is_some() {
            return "git push".into();
        }
        let remotes = self.ask(&["remote"]).unwrap_or_default();
        // It goes in a terminal: a name that is not plain is for who chose it to write.
        let plain = |name: &&str| {
            name.starts_with(|first: char| first.is_ascii_alphanumeric())
                && name
                    .chars()
                    .all(|one| one.is_ascii_alphanumeric() || "._-".contains(one))
        };
        remotes
            .lines()
            .find(plain)
            .map_or(String::new(), |name| format!("git push -u {name} HEAD"))
    }

    /// The last commits of this branch that no remote has, by their whole names.
    pub fn unsent(&self) -> Vec<String> {
        let all = self.ask(&["rev-list", UNSENT, "HEAD", "--not", "--remotes"]);
        all.unwrap_or_default().lines().map(String::from).collect()
    }

    /// The last commit messages, the newest first.
    pub fn log(&self) -> String {
        self.ask(&["log", LOG, "--format=%B%x00"])
            .unwrap_or_default()
            .replace("\n\0", "\n---")
    }

    /// The last commit, "" when there is none.
    pub fn head(&self) -> String {
        self.name_of("HEAD")
    }

    /// The commit before the last one, "" when there is none.
    pub fn parent(&self) -> String {
        self.name_of("HEAD~1")
    }

    /// The whole name of a commit, "" when it does not exist.
    fn name_of(&self, commit: &str) -> String {
        let name = self.ask(&["rev-parse", "--verify", "--quiet", commit]);
        name.unwrap_or_default().trim().to_owned()
    }

    /// The commits made after this one in this folder, the newest first. `None` when the last one does not follow it.
    pub fn since(&self, commit: &str) -> Option<String> {
        self.ask(&["merge-base", "--is-ancestor", commit, "HEAD"])?;
        let range = format!("{commit}..HEAD");
        let log = self.ask(&[
            "log",
            RECENT,
            "--format=%h %s",
            "--stat=100",
            &range,
            "--",
            ".",
        ])?;
        Some(log.trim().to_owned())
    }

    /// Whether a commit runs programs here, outside of any sandbox.
    pub fn has_hooks(&self) -> bool {
        let entries = self
            .git_path("hooks")
            .and_then(|folder| std::fs::read_dir(folder).ok());
        entries.into_iter().flatten().flatten().any(|entry| {
            let path = entry.path();
            path.is_file() && path.extension().is_none() && access(&path, Access::EXEC_OK).is_ok()
        })
    }

    /// Where git keeps something, whatever the layout of the repository.
    fn git_path(&self, name: &str) -> Option<PathBuf> {
        Some(
            self.folder.join(
                self.ask(&["rev-parse", "--git-path", name])?
                    .trim_end_matches('\n'),
            ),
        )
    }

    /// A quick question; `None` when git says no.
    fn ask(&self, options: &[&str]) -> Option<String> {
        let (ended, printed) = self.run(options, &[], &Stop::default(), QUICK).ok()?;
        (ended.code == Some(0)).then_some(printed)
    }

    /// Runs git on some files. What it complains about is the error.
    fn must(
        &self,
        options: &[&str],
        paths: &[String],
        stop: &Stop,
        time: Duration,
    ) -> io::Result<String> {
        let (ended, printed) = self.run(options, paths, stop, time)?;
        match ended.code {
            Some(0) => Ok(printed),
            None => Err(io::Error::other("git was stopped, or took too long")),
            Some(_) => {
                let said = [ended.errors.trim(), printed.trim()]
                    .into_iter()
                    .find(|said| !said.is_empty());
                Err(io::Error::other(
                    said.unwrap_or("git refused, without a word").to_owned(),
                ))
            }
        }
    }

    /// Git in the folder: it never asks anything, and takes paths as they are written.
    fn command(&self, options: &[&str]) -> Command {
        let mut command = Command::new("git");
        command.arg("-C").arg(&self.folder).args(options);
        command.envs([
            ("GIT_TERMINAL_PROMPT", "0"),
            ("GIT_EDITOR", "true"),
            ("LC_ALL", "C.UTF-8"),
            ("GIT_LITERAL_PATHSPECS", "1"),
        ]);
        command
    }

    /// Runs git on some files.
    fn run(
        &self,
        options: &[&str],
        paths: &[String],
        stop: &Stop,
        time: Duration,
    ) -> io::Result<(Ended, String)> {
        let mut command = self.command(options);
        if !paths.is_empty() {
            command.arg("--").args(paths);
        }
        let mut printed = String::new();
        let ended = process::run(
            &mut command,
            &mut |line| printed.push_str(&line),
            stop,
            time,
        )?;
        Ok((ended, printed))
    }
}

/// Which of these files are not in the list.
pub fn without(paths: &[String], left_out: &[String]) -> Vec<String> {
    let left_out: BTreeSet<&String> = left_out.iter().collect();
    paths
        .iter()
        .filter(|path| !left_out.contains(path))
        .cloned()
        .collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::fs;

    /// Runs git in a test repository, and returns what it prints.
    pub fn git(folder: &Path, options: &[&str]) -> String {
        let done = Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(options)
            .output()
            .unwrap();
        assert!(
            done.status.success(),
            "{}",
            String::from_utf8_lossy(&done.stderr)
        );
        String::from_utf8_lossy(&done.stdout).into_owned()
    }

    /// Makes a repository with one commit that holds `a.txt`.
    pub fn repository(folder: &Path) {
        git(folder, &["init", "--quiet", "--initial-branch=main"]);
        git(folder, &["config", "user.name", "Test"]);
        git(folder, &["config", "user.email", "test@example.com"]);
        git(folder, &["config", "core.hooksPath", ".git/hooks"]);
        fs::write(folder.join("a.txt"), "one\n").unwrap();
        git(folder, &["add", "."]);
        git(folder, &["commit", "--quiet", "--message=feat: first"]);
    }

    /// Adds a program that runs at each commit.
    pub fn hook(folder: &Path, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        let path = folder.join(".git/hooks/pre-commit");
        fs::create_dir_all(folder.join(".git/hooks")).unwrap();
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn paths(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).into()).collect()
    }

    #[test]
    fn a_folder_hears_of_its_own_new_commits_only() {
        let dir = tempfile::tempdir().unwrap();
        repository(dir.path());
        let sub = dir.path().join("sub");
        fs::create_dir(&sub).unwrap();
        let repo = Repository::of(&sub).unwrap();
        let start = repo.head();
        for name in ["top.txt", "sub/in.txt"] {
            fs::write(dir.path().join(name), "x").unwrap();
            git(dir.path(), &["add", "."]);
            git(dir.path(), &["commit", "-qm", &format!("add {name}")]);
        }
        let news = repo.since(&start).unwrap();
        assert!(
            news.contains("add sub/in.txt") && !news.contains("top.txt"),
            "{news}"
        );
        assert_eq!(repo.since(&repo.head()).unwrap(), "");
        assert_eq!(
            repo.parent(),
            git(dir.path(), &["rev-parse", "HEAD~1"]).trim()
        );
        // The history was written again: the last commit seen is not in it.
        let lost = repo.head();
        git(dir.path(), &["commit", "-q", "--amend", "-m", "other"]);
        assert_eq!(repo.since(&lost), None);
    }

    #[test]
    fn only_the_given_files_are_committed_and_the_rest_stays_staged() {
        let dir = tempfile::tempdir().unwrap();
        repository(dir.path());
        for (name, text) in [("mine.txt", "m"), ("new [1].txt", "n"), ("a.txt", "two\n")] {
            fs::write(dir.path().join(name), text).unwrap();
        }
        git(dir.path(), &["add", "mine.txt"]);
        let repo = Repository::of(dir.path()).unwrap();
        let wanted = paths(&["a.txt", "new [1].txt"]);
        assert_eq!(repo.changed(&wanted).unwrap(), wanted);
        let made = repo
            .commit(&wanted, "feat: two\n\n- why", &Stop::default())
            .unwrap();
        assert_eq!(git(dir.path(), &["log", "-1", "--format=%h"]).trim(), made);
        assert_eq!(git(dir.path(), &["status", "--porcelain"]), "A  mine.txt\n");
        assert!(
            repo.log().starts_with("feat: two\n\n- why\n---") && repo.log().contains("feat: first")
        );
    }

    #[test]
    fn what_git_would_ignore_is_told_before_it_is_there() {
        let dir = tempfile::tempdir().unwrap();
        repository(dir.path());
        fs::write(dir.path().join(".gitignore"), "*.log\n").unwrap();
        let repo = Repository::of(dir.path()).unwrap();
        let files = paths(&["a.txt", "é \"b\".log", "out/c.o", ":(top)\nline.log"]);
        let told =
            |rules| -> Vec<String> { repo.would_ignore(&files, rules).into_iter().collect() };
        assert_eq!(told(None), [":(top)\nline.log", "é \"b\".log"]);
        // The agent wrote more rules, which wait with the rest.
        let rules = dir.path().join("waiting");
        fs::write(&rules, "/out/\n").unwrap();
        assert_eq!(
            told(Some(&rules)),
            [":(top)\nline.log", "out/c.o", "é \"b\".log"]
        );
        assert!(repo.would_ignore(&[], None).is_empty());
        let many: Vec<String> = (0..20_000)
            .map(|n| format!("deep/folder/{n}.log"))
            .collect();
        assert_eq!(repo.would_ignore(&many, None).len(), many.len());
    }

    #[test]
    fn a_folder_inside_a_repository_speaks_of_its_own_files() {
        let dir = tempfile::tempdir().unwrap();
        repository(dir.path());
        let inside = dir.path().join("sub");
        fs::create_dir(&inside).unwrap();
        fs::write(inside.join("b.txt"), "b").unwrap();
        fs::write(inside.join("c.log"), "c").unwrap();
        fs::write(dir.path().join(".gitignore"), "*.log\n").unwrap();
        let (repo, both) = (Repository::of(&inside).unwrap(), paths(&["b.txt", "c.log"]));
        assert_eq!(repo.changed(&both).unwrap(), ["b.txt"]);
        assert_eq!(repo.ignored(&both), ["c.log"]);
        assert_eq!(without(&both, &repo.ignored(&both)), ["b.txt"]);
        repo.commit(&paths(&["b.txt"]), "feat: b", &Stop::default())
            .unwrap();
        assert_eq!(
            git(dir.path(), &["show", "--format=", "--name-only"]),
            "sub/b.txt\n"
        );
    }

    #[test]
    fn a_refused_commit_leaves_the_files_unstaged_and_says_why() {
        let dir = tempfile::tempdir().unwrap();
        repository(dir.path());
        let repo = Repository::of(dir.path()).unwrap();
        assert!(!repo.has_hooks());
        hook(dir.path(), "echo 'lint failed' >&2; exit 1");
        fs::write(dir.path().join("b.txt"), "b").unwrap();
        let error = repo
            .commit(&paths(&["b.txt"]), "feat: b", &Stop::default())
            .unwrap_err();
        assert!(error.to_string().contains("lint failed") && repo.has_hooks());
        assert_eq!(git(dir.path(), &["status", "--porcelain"]), "?? b.txt\n");
    }

    #[test]
    fn a_repository_says_when_it_takes_no_commit() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Repository::of(dir.path()).is_none());
        repository(dir.path());
        let repo = Repository::of(dir.path()).unwrap();
        assert_eq!(
            repo.state(),
            Git {
                branch: "main".into(),
                refusal: String::new()
            }
        );
        fs::write(dir.path().join(".git/MERGE_HEAD"), "x").unwrap();
        assert!(repo.state().refusal.contains("merge"));
        fs::remove_file(dir.path().join(".git/MERGE_HEAD")).unwrap();
        git(dir.path(), &["checkout", "--quiet", "--detach"]);
        assert!(repo.state().refusal.contains("No branch"));
    }
}
