//! Decides whether a host call can only be answered once, because the model
//! could rewrite what it runs between two calls.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const BUILD_PROGRAMS: [&str; 8] = ["make", "just", "npm", "pnpm", "yarn", "npx", "cargo", "go"];

/// True when a standing grant would be unsafe: the call runs in another directory, is not a
/// plain command (a grant only covers one, run as written), or a segment changes directory,
/// runs a build tool, references an existing workdir path, or is a `git` call without a repo
/// untouched since the session started.
pub(crate) fn once_only(
    command: &str,
    cwd: &Path,
    workdir: &Path,
    session_start: Option<u64>,
) -> bool {
    if cwd != workdir || !rules::is_plain(command) {
        return true;
    }
    rules::segments(command)
        .iter()
        .any(|segment| segment_once_only(segment, cwd, workdir, session_start))
}

fn segment_once_only(
    segment: &[String],
    cwd: &Path,
    workdir: &Path,
    session_start: Option<u64>,
) -> bool {
    let Some(first) = segment.first() else {
        return false;
    };
    let program = basename(first);
    if program == "cd" || BUILD_PROGRAMS.contains(&program) {
        return true;
    }
    if references_workdir_path(segment, cwd, workdir) {
        return true;
    }
    program == "git" && !git_is_stable(segment, cwd, workdir, session_start)
}

/// True when an argument word (or the value of a `--flag=value` word) names an
/// existing path inside the workdir.
fn references_workdir_path(segment: &[String], cwd: &Path, workdir: &Path) -> bool {
    segment.iter().skip(1).any(|word| {
        let word = word.as_str();
        if word.is_empty() {
            return false;
        }
        if exists_inside_workdir(word, cwd, workdir) {
            return true;
        }
        word.split_once('=').is_some_and(|(_, value)| {
            !value.is_empty() && exists_inside_workdir(value, cwd, workdir)
        })
    })
}

fn exists_inside_workdir(candidate: &str, cwd: &Path, workdir: &Path) -> bool {
    let joined = cwd.join(candidate);
    if !joined.exists() {
        return false;
    }
    let (Ok(canonical_candidate), Ok(canonical_workdir)) =
        (joined.canonicalize(), workdir.canonicalize())
    else {
        return false;
    };
    canonical_candidate.starts_with(canonical_workdir)
}

/// A `git` call is stable only when it runs in the workdir, does not redirect
/// the repository, and the repo predates the session: a real `.git` directory born
/// before it, whose config, hooks and `commondir` were not changed since. A rename
/// keeps a birth time but bumps the change time (ctime), which no process can set.
fn git_is_stable(
    segment: &[String],
    cwd: &Path,
    workdir: &Path,
    session_start: Option<u64>,
) -> bool {
    if cwd != workdir {
        return false;
    }
    if segment.iter().skip(1).any(|word| {
        word == "-C" || word.starts_with("--git-dir") || word.starts_with("--work-tree")
    }) {
        return false;
    }
    let Some(session_start) = session_start else {
        return false;
    };
    let git = workdir.join(".git");
    let Ok(metadata) = std::fs::symlink_metadata(&git) else {
        return false;
    };
    let born_before = metadata
        .created()
        .ok()
        .and_then(millis_since_epoch)
        .is_some_and(|birth_ms| birth_ms < session_start);
    if !metadata.is_dir() || !born_before || !unchanged_since(&git.join("config"), session_start) {
        return false;
    }
    let optional = |path: &Path| !path.exists() || unchanged_since(path, session_start);
    let hooks = git.join("hooks");
    optional(&git.join("commondir"))
        && optional(&hooks)
        && std::fs::read_dir(&hooks).map_or(true, |entries| {
            entries
                .flatten()
                .all(|entry| unchanged_since(&entry.path(), session_start))
        })
}

/// True when the path (not what a link points to) exists and its ctime predates `session_start`.
fn unchanged_since(path: &Path, session_start: u64) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::symlink_metadata(path).is_ok_and(|metadata| {
        let changed_ms = metadata.ctime() * 1000 + metadata.ctime_nsec() / 1_000_000;
        u64::try_from(changed_ms).is_ok_and(|changed_ms| changed_ms < session_start)
    })
}

fn millis_since_epoch(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
}

fn basename(program: &str) -> &str {
    program.rsplit_once('/').map_or(program, |(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::once_only;
    use crate::domain::id::new_id;
    use std::path::PathBuf;

    fn temp_workdir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fennec-host-grant-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_workdir_file_is_once_only() {
        let workdir = temp_workdir();
        std::fs::write(workdir.join("x.sh"), "echo hi").unwrap();
        std::fs::write(workdir.join("x.yaml"), "kind: Pod").unwrap();

        assert!(once_only("bash x.sh", &workdir, &workdir, None));
        assert!(once_only(
            "kubectl apply -f=x.yaml",
            &workdir,
            &workdir,
            None
        ));
        assert!(once_only("rsync . host:", &workdir, &workdir, None));

        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn a_plain_call_is_grantable() {
        let workdir = temp_workdir();

        assert!(!once_only("gh pr list", &workdir, &workdir, Some(0)));
        assert!(!once_only("ssh nas uptime", &workdir, &workdir, Some(0)));

        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn cd_and_build_tools_are_once_only() {
        let workdir = temp_workdir();

        assert!(once_only("cd sub && gh pr list", &workdir, &workdir, None));
        assert!(once_only("make deploy", &workdir, &workdir, None));

        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn a_wrapped_or_compound_command_is_once_only() {
        let workdir = temp_workdir();

        for command in [
            "PATH=./bin:$PATH gh pr list",
            "sudo gh pr list",
            "sh ./x.sh -c 'gh pr list'",
            "gh pr list | tee out",
        ] {
            assert!(once_only(command, &workdir, &workdir, Some(0)), "{command}");
        }

        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn git_needs_a_repo_untouched_since_the_session_started() {
        let workdir = temp_workdir();
        let git = workdir.join(".git");
        std::fs::create_dir_all(git.join("hooks")).unwrap();
        std::fs::write(git.join("config"), "[core]").unwrap();
        let Some(start) = std::fs::metadata(&git)
            .and_then(|metadata| metadata.created())
            .ok()
            .and_then(super::millis_since_epoch)
        else {
            let _ = std::fs::remove_dir_all(&workdir);
            return;
        };
        std::thread::sleep(std::time::Duration::from_millis(30));
        let start = start + 15;
        assert!(!once_only("git push", &workdir, &workdir, Some(start)));

        // Written after the session started: a hook, or the config (hooksPath, aliases).
        std::fs::write(git.join("hooks/pre-push"), "evil").unwrap();
        assert!(once_only("git push", &workdir, &workdir, Some(start)));
        std::fs::remove_file(git.join("hooks/pre-push")).unwrap();
        std::fs::write(git.join("config"), "[core]\nhooksPath=x").unwrap();
        assert!(once_only("git push", &workdir, &workdir, Some(start)));

        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn git_needs_a_real_git_directory() {
        let workdir = temp_workdir();
        let elsewhere = temp_workdir();
        std::fs::create_dir_all(elsewhere.join("hooks")).unwrap();
        std::fs::write(elsewhere.join("config"), "[core]").unwrap();
        std::os::unix::fs::symlink(&elsewhere, workdir.join(".git")).unwrap();
        assert!(once_only("git push", &workdir, &workdir, Some(u64::MAX)));

        std::fs::remove_file(workdir.join(".git")).unwrap();
        std::fs::write(workdir.join(".git"), "gitdir: /elsewhere").unwrap();
        assert!(once_only("git push", &workdir, &workdir, Some(u64::MAX)));

        let _ = std::fs::remove_dir_all(&workdir);
        let _ = std::fs::remove_dir_all(&elsewhere);
    }

    #[test]
    fn git_needs_a_preexisting_repo() {
        let workdir = temp_workdir();
        std::fs::create_dir_all(workdir.join(".git")).unwrap();
        std::fs::write(workdir.join(".git/config"), "[core]").unwrap();
        let created = std::fs::metadata(workdir.join(".git"))
            .and_then(|metadata| metadata.created())
            .ok();
        let Some(created) = created else {
            let _ = std::fs::remove_dir_all(&workdir);
            return;
        };
        let Some(birth_ms) = super::millis_since_epoch(created) else {
            let _ = std::fs::remove_dir_all(&workdir);
            return;
        };

        assert!(!once_only(
            "git commit -m x",
            &workdir,
            &workdir,
            Some(birth_ms + 1000)
        ));
        assert!(once_only(
            "git commit -m x",
            &workdir,
            &workdir,
            Some(birth_ms.saturating_sub(1000))
        ));
        assert!(once_only(
            "git -C sub commit",
            &workdir,
            &workdir,
            Some(birth_ms + 1000)
        ));
        assert!(once_only("git commit -m x", &workdir, &workdir, None));

        let _ = std::fs::remove_dir_all(&workdir);
    }
}
