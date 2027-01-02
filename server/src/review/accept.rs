//! Puts the files the user accepts in their folder, and commits them when asked. Nothing of theirs is ever lost.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use fennec_core::changes::{Change, ChangeKind};
use fennec_core::conversation::{Conversation, Phase, Refused, Role};
use fennec_core::filed::{Committed, Filed};
use fennec_core::filing::Filing;
use fennec_core::text::{capital, plural};
use fennec_core::view::approval::Place;
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, Result};
use crate::factory::{after, tasks};
use crate::fennec::Fennec;
use crate::preview::pages;
use crate::review::diff::stamp;
use crate::review::filed;
use crate::review::git::{self, Repository};
use crate::review::losses;
use crate::stop::Stop;
use crate::store::now;
use crate::workspace::catch_up::{is_behind, is_torn};
use crate::workspace::copies::Copies;
use crate::workspace::folders;
use crate::workspace::tree::{copy_entry, exists, remove, same, stays};

/// A session without a folder keeps its files.
pub(super) const NO_FOLDER: Refused = Refused("This session has no folder to put files in");

/// Where git reads what it ignores.
const RULES: &str = ".gitignore";

/// What the user decided.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Decision {
    /// The files. The others keep waiting, but for a deletion nothing could give back: its file stays. When not given, all
    /// of them but those.
    pub paths: Option<Vec<String>>,
    /// Also commit them, with this message.
    pub commit: Option<Commit>,
    /// Nobody was asked: the user chose so, for this session or for this folder. Never said by a page.
    #[serde(skip)]
    pub alone: Option<Filing>,
}

/// The commit to make of accepted files.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Commit {
    /// Its message.
    pub message: String,
    /// The branch the user saw when they decided.
    pub branch: String,
}

/// What came of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Accepted {
    /// Files put in place.
    pub applied: Vec<String>,
    /// Files left alone, because the user changed them meanwhile.
    pub conflicts: Vec<String>,
    /// Name of the commit, when one was made.
    pub commit: Option<String>,
    /// Why there is no commit although one was asked.
    pub commit_error: String,
    /// Files in place but not in the commit: git ignores them.
    pub left_out: Vec<String>,
    /// Files that were to be deleted, and that the user did not let go: nothing could give them back.
    pub stays: Vec<String>,
    /// All of this, in words.
    pub said: String,
}

/// Where the files that wait go, for the card: without a folder they stay where the agent made them. Nothing is looked up while no file waits
/// and no commit was made.
pub fn place(app: &Fennec, c: &Conversation) -> Place {
    let commits = c
        .filed
        .iter()
        .any(|one| one.commit.is_some() && !one.undone);
    if c.pending.is_empty() && !commits {
        return Place::default();
    }
    let repo = c
        .source
        .as_deref()
        .and_then(|source| Repository::of(Path::new(source)));
    let looked = repo.as_ref().filter(|_| commits);
    let unsent = looked.map_or_else(Vec::new, Repository::unsent);
    if c.pending.is_empty() {
        return Place {
            unsent,
            ..Place::default()
        };
    }
    let folder = c
        .source
        .as_ref()
        .map_or_else(|| app.store.copies(&c.id).work(), PathBuf::from);
    Place {
        folder: folders::shown(&folder, &app.config.home),
        lost: c
            .source
            .as_deref()
            .map(|source| {
                let copies = app.store.copies(&c.id);
                losses::of(Path::new(source), repo.as_ref(), &copies, &c.pending)
            })
            .unwrap_or_default(),
        ignored: repo
            .as_ref()
            .map(|repo| ignored(repo, &app.store.copies(&c.id), &c.pending))
            .unwrap_or_default(),
        behind: c.source.as_deref().map_or(0, |source| {
            let (source, copies) = (Path::new(source), app.store.copies(&c.id));
            let behind = |change: &&Change| is_behind(source, &copies, &change.path);
            c.pending.iter().filter(behind).count()
        }),
        git: repo.map(|repo| repo.state()),
        unsent,
    }
}

/// The files that wait and that git would leave out of a commit, with the rules that wait too.
pub(super) fn ignored(repo: &Repository, copies: &Copies, pending: &[Change]) -> BTreeSet<String> {
    let paths: Vec<String> = pending.iter().map(|change| change.path.clone()).collect();
    let rules = paths.iter().any(|path| path == RULES);
    let rules = rules.then(|| copies.work().join(RULES));
    repo.would_ignore(&paths, rules.filter(|rules| rules.is_file()).as_deref())
}

/// Said when the system refused the first file.
const NOTHING_PUT: &str = "Nothing was put in your folder";

/// Accepts files. With a commit, either it is made or nothing moves.
pub fn accept(app: &Fennec, id: &str, decision: &Decision) -> Result<Accepted> {
    let _hold = app.store.hold(id, "Putting the files in place")?;
    let c = app.store.get(id)?;
    let folder = c.source.as_ref().map(PathBuf::from).ok_or(NO_FOLDER)?;
    app.turns
        .with(&folder, || put_in_place(app, &c, &folder, decision))
}

/// Puts the files of a conversation in its folder, where nobody else does meanwhile.
fn put_in_place(
    app: &Fennec,
    c: &Conversation,
    folder: &Path,
    decision: &Decision,
) -> Result<Accepted> {
    let id = &c.id;
    let copies = app.store.copies(id);
    let lost = losses::of(folder, Repository::of(folder).as_ref(), &copies, &c.pending);
    let wanted = select(&c.pending, decision.paths.as_deref(), &lost)?;
    let paths: Vec<String> = wanted.iter().map(|change| change.path.clone()).collect();
    let torn = wanted.iter().copied();
    let torn: Vec<&Change> = torn
        .filter(|change| is_torn(&copies.work().join(&change.path)))
        .collect();
    if !torn.is_empty() {
        return Err(ApiError::busy(format!(
            "{} still holds your version and the one of the agent, between marks. Nothing moved: ask it to put them together, or leave it out.",
            names(&torn).join(", ")
        )));
    }
    let commit = match &decision.commit {
        Some(commit) => Some((ready(folder, commit, &paths)?, commit)),
        None => None,
    };
    fs::create_dir_all(folder).map_err(|error| ApiError::of_system(NOTHING_PUT, &error))?;
    let (free, conflicts): (Vec<&Change>, Vec<&Change>) = wanted
        .into_iter()
        .partition(|change| !conflicts(folder, &copies, change));
    let mut done = Accepted {
        conflicts: names(&conflicts),
        ..Accepted::default()
    };
    if commit.is_some() && !done.conflicts.is_empty() {
        let who = authors(app, c, folder, &done.conflicts)
            .into_iter()
            .map(|(who, files)| {
                format!("{} changed {} meanwhile.", capital(&who), files.join(", "))
            })
            .collect::<Vec<_>>();
        return Err(ApiError::busy(format!(
            "{} Nothing was committed: leave it out, or look at both versions first.",
            who.join(" ")
        )));
    }
    let stamp = jiff::Zoned::now().strftime("%Y%m%d%H%M%S%3f").to_string();
    let replaced = copies.replaced().join(&stamp);
    let differences = filed::differences(&copies, &free);
    for (placed, change) in free.iter().enumerate() {
        put(folder, &copies, &replaced, change).map_err(|error| {
            let what = match placed {
                0 => NOTHING_PUT.to_owned(),
                _ => format!("Only {placed} of {} files went in your folder", free.len()),
            };
            ApiError::of_system(&what, &error)
        })?;
    }
    done.applied = names(&free);
    if let Some((repo, commit)) = &commit {
        app.store.update(id, |c| c.activity = "Committing".into())?;
        done.left_out = repo.ignored(&done.applied);
        let files = git::without(&done.applied, &done.left_out);
        match record(repo, &files, &commit.message, &app.store.stop(id)?) {
            Ok(name) => done.commit = Some(name),
            Err(error) => {
                for change in &free {
                    take_back(folder, &copies, &replaced, change)?;
                }
                done = Accepted {
                    commit_error: error.to_string(),
                    ..Accepted::default()
                };
            }
        }
    }
    let went = (!free.is_empty() && done.commit_error.is_empty()).then(|| Filed {
        id: stamp,
        at: now(),
        changes: filed::placed(folder, &free),
        commit: done
            .commit
            .clone()
            .zip(commit)
            .map(|(name, (repo, commit))| Committed {
                name,
                branch: commit.branch.clone(),
                message: commit.message.clone(),
                push: repo.push(),
            }),
        undone: false,
    });
    if let Some(went) = &went {
        // The files are there: not being able to show them again is no reason to say otherwise.
        let _ = filed::keep(&copies, &went.id, &differences);
    }
    if done.commit.is_some() {
        after::committed(app, c, true)?;
    }
    // Without the user, it keeps waiting for them.
    if done.commit_error.is_empty() && decision.alone.is_none() {
        let refused = lost.into_iter().filter(|path| !paths.contains(path));
        done.stays = refused.collect();
        losses::restore(&copies, &done.stays)?;
    }
    done.said = said(
        &done,
        &authors(app, c, folder, &done.conflicts),
        c,
        &folders::shown(folder, &app.config.home),
        decision,
    );
    let pending = copies.pending();
    app.store.update(id, |c| {
        c.rest();
        c.set_pending(pending);
        if !done.commit_error.is_empty() {
            return c.fail(&done.said, now());
        }
        c.accepted_at = now();
        if c.pending.is_empty() {
            c.accepted(now());
        }
        c.say(
            Role::System,
            done.said.clone(),
            went.as_ref().map_or_else(now, |went| went.at),
        );
        went.into_iter().for_each(|went| c.file(went));
        if let Some(message) = c.messages.last_mut() {
            message.unasked = decision.alone.is_some();
        }
    })?;
    if c.is_work() && app.store.get(id)?.pending.is_empty() {
        tasks::accepted(app, id)?;
    }
    Ok(done)
}

/// Accepts and commits a proved work without asking, when the user chose so and nothing stands in the way.
pub fn by_itself(app: &Fennec, id: &str) -> Result<()> {
    let c = app.store.get(id)?;
    let proved = c.phase == Phase::Done && c.report.as_ref().is_some_and(|report| report.proof_ok);
    let repo = c
        .source
        .as_deref()
        .and_then(|source| Repository::of(Path::new(source)));
    let (Some(repo), Some(proposal)) = (repo, &c.proposal) else {
        return Ok(());
    };
    if !c.auto_commit || !proved || c.pending.is_empty() {
        return Ok(());
    }
    if repo.has_hooks() {
        // They would run what the agent wrote, outside of the sandbox, before anyone read it.
        return Err(ApiError::busy(
            "this repository runs programs at each commit, outside of the sandbox. Look at the files, then confirm.",
        ));
    }
    let copies = app.store.copies(id);
    let folder = Path::new(c.source.as_deref().unwrap_or_default());
    let lost = losses::of(folder, Some(&repo), &copies, &c.pending);
    if !lost.is_empty() {
        let list = lost.into_iter().collect::<Vec<_>>().join(", ");
        return Err(ApiError::busy(format!(
            "it deletes {list}, and git could not give it back. Look at the files, then confirm."
        )));
    }
    let commit = Commit {
        message: proposal.message.clone(),
        branch: repo.state().branch,
    };
    let decision = Decision {
        paths: None,
        commit: Some(commit),
        alone: None,
    };
    if accept(app, id, &decision)?.commit.is_none() {
        // The log already says why.
        return Ok(());
    }
    after::committed(app, &c, false)
}

/// Drops every change that waits. `done` when the user says that nothing more is to do: the task of the work is ticked,
/// else it is to do again.
pub fn discard(app: &Fennec, id: &str, done: bool) -> Result<()> {
    let _hold = app.store.hold(id, "Dropping its changes")?;
    let copies = app.store.copies(id);
    app.apps.stop(id);
    let dropped = copies.pending();
    // A large file is not kept: what would not all come back is not offered.
    let whole = !dropped
        .iter()
        .any(|change| stays(&copies.work().join(&change.path)));
    let kept = whole.then(|| copies.keep(&dropped).ok()).flatten();
    copies.reset()?;
    let pending = copies.pending();
    app.store.update(id, |c| {
        c.discarded(kept, now());
        c.set_pending(pending);
    })?;
    // A session never ticks its own.
    if done && app.store.get(id)?.is_work() {
        tasks::accepted(app, id)?;
    }
    Ok(())
}

/// Brings back the changes that were just dropped. They wait again, without the plan nor the result they came with.
pub fn restore(app: &Fennec, id: &str) -> Result<()> {
    let kept = app.store.get(id)?.dropped().cloned();
    let kept = kept.ok_or(Refused("Nothing was dropped just before"))?;
    let _hold = app.store.hold(id, "Bringing its changes back")?;
    let copies = app.store.copies(id);
    copies.put_back(&kept)?;
    let pending = copies.pending();
    app.store.update(id, |c| {
        c.restored();
        c.set_pending(pending);
    })
}

/// Deletes a file of the preview from the agent's copy. One the user has too becomes a change that waits for their word.
pub fn delete(app: &Fennec, id: &str, path: &str) -> Result<()> {
    let _hold = app.store.hold(id, "Deleting a file")?;
    let copies = app.store.copies(id);
    pages::delete(&copies.work(), path)?;
    let pending = copies.pending();
    app.store.update(id, |c| c.set_pending(pending))
}

/// The changes the user chose. A path that does not wait is an error: what they saw is no longer true.
/// Without a choice, all of them but the deletions nothing could give back.
fn select<'a>(
    pending: &'a [Change],
    paths: Option<&[String]>,
    lost: &BTreeSet<String>,
) -> Result<Vec<&'a Change>> {
    let Some(paths) = paths else {
        let free = pending.iter().filter(|change| !lost.contains(&change.path));
        return Ok(free.collect());
    };
    if paths.is_empty() {
        return Err(ApiError::invalid("Choose at least one file"));
    }
    let find = |path: &String| pending.iter().find(|change| change.path == *path);
    paths
        .iter()
        .map(|path| {
            find(path).ok_or_else(|| ApiError::busy(format!("{path} is no longer waiting")))
        })
        .collect()
}

/// The repository to commit in, once everything a commit needs is there.
fn ready(folder: &Path, commit: &Commit, paths: &[String]) -> Result<Repository> {
    if commit.message.trim().is_empty() {
        return Err(ApiError::invalid("Write a commit message"));
    }
    let repo = Repository::of(folder)
        .ok_or_else(|| ApiError::busy("This folder is not in a git repository"))?;
    let state = repo.state();
    if !state.refusal.is_empty() {
        return Err(ApiError::busy(state.refusal));
    }
    if state.branch != commit.branch {
        let (now, seen) = (state.branch, &commit.branch);
        return Err(ApiError::busy(format!(
            "The repository is now on {now}, not on {seen}. Nothing was committed."
        )));
    }
    let own = repo.changed(paths)?;
    if !own.is_empty() {
        let list = own.join(", ");
        return Err(ApiError::busy(format!(
            "You have changes of your own in {list}, not committed. Commit them first, or accept without a commit."
        )));
    }
    Ok(repo)
}

/// Commits the files that differ from the last commit.
fn record(repo: &Repository, files: &[String], message: &str, stop: &Stop) -> io::Result<String> {
    let changed = if files.is_empty() {
        Vec::new()
    } else {
        repo.changed(files)?
    };
    if changed.is_empty() {
        return Err(io::Error::other(
            "nothing to commit, git ignores these files or already has them",
        ));
    }
    repo.commit(&changed, message, stop)
}

/// Who changed these files of the folder since the agent read them: another session that put them there, else the user.
fn authors(
    app: &Fennec,
    c: &Conversation,
    folder: &Path,
    files: &[String],
) -> BTreeMap<String, Vec<String>> {
    let mut found = BTreeMap::<String, Vec<String>>::new();
    for file in files {
        let now = stamp(&folder.join(file));
        let put = app.store.pick(|other| {
            let here = other.id != c.id && other.source == c.source;
            let went = other.filed.iter().filter(|filed| here && !filed.undone);
            let mut changes = went.flat_map(|filed| &filed.changes);
            changes
                .any(|change| change.path == *file && change.stamp == now)
                .then(|| format!("the session “{}”", other.title))
        });
        let who = put.into_iter().next().unwrap_or_else(|| "you".into());
        found.entry(who).or_default().push(file.clone());
    }
    found
}

/// Whether putting a file in place would lose something of the user, or write outside of their folder.
pub(super) fn conflicts(folder: &Path, copies: &Copies, change: &Change) -> bool {
    let target = folder.join(&change.path);
    let (base, work) = (
        copies.base().join(&change.path),
        copies.work().join(&change.path),
    );
    if leaves(folder, &target) || (target.is_dir() && !target.is_symlink()) {
        return true;
    }
    if !exists(&target) {
        // They removed what the agent only changed.
        return change.kind == ChangeKind::Modified && exists(&base);
    }
    !same(&target, &base) && !same(&target, &work)
}

/// Whether a path goes through a link out of the folder.
pub(super) fn leaves(folder: &Path, target: &Path) -> bool {
    let Ok(root) = folder.canonicalize() else {
        return true;
    };
    let outside = |path: &Path| {
        path.canonicalize()
            .is_ok_and(|path| !path.starts_with(&root))
    };
    // The closest folder that exists: the others are still to be made.
    let parent = target.ancestors().skip(1).find(|path| exists(path));
    parent.is_none_or(outside) || (target.is_symlink() && outside(target))
}

/// Puts one file in place, after a copy of the one it replaces. The base follows: it no longer waits.
fn put(folder: &Path, copies: &Copies, replaced: &Path, change: &Change) -> io::Result<()> {
    let path = &change.path;
    let (target, work) = (folder.join(path), copies.work().join(path));
    copy_entry(&target, &replaced.join(path))?;
    for place in [&target, &copies.base().join(path)] {
        remove(place)?;
        if change.kind != ChangeKind::Deleted {
            copy_entry(&work, place)?;
        }
    }
    Ok(())
}

/// Undoes `put` once the commit is refused: the file waits again.
///
/// What was written in it meanwhile, by a check that formats for example, goes to the agent's copy: nothing is lost, and
/// the user reads it before the next try. Folders made for new files stay, empty: git does not see them.
fn take_back(folder: &Path, copies: &Copies, replaced: &Path, change: &Change) -> io::Result<()> {
    let path = &change.path;
    let (target, work) = (folder.join(path), copies.work().join(path));
    if exists(&target) && !same(&target, &work) {
        remove(&work)?;
        copy_entry(&target, &work)?;
    }
    for place in [&target, &copies.base().join(path)] {
        remove(place)?;
        copy_entry(&replaced.join(path), place)?;
    }
    Ok(())
}

/// Paths of some changes.
fn names(changes: &[&Change]) -> Vec<String> {
    changes.iter().map(|change| change.path.clone()).collect()
}

/// What happened, for the log.
fn said(
    done: &Accepted,
    authors: &BTreeMap<String, Vec<String>>,
    c: &Conversation,
    folder: &str,
    decision: &Decision,
) -> String {
    if !done.commit_error.is_empty() {
        return format!(
            "Git refused the commit. Nothing moved, the files still wait.\n{}",
            done.commit_error
        );
    }
    let why = match decision.alone {
        Some(Filing::Session) => ", without asking, as you chose for this session",
        Some(Filing::Always) => ", without asking, as you chose for this folder",
        Some(Filing::Ask) | None => "",
    };
    let mut said = match done.applied.len() {
        0 => format!("Nothing was put in {folder}."),
        count => format!("{} put in {folder}{why}.", plural(count, "file")),
    };
    if let (Some(name), Some(commit)) = (&done.commit, &decision.commit) {
        let subject = commit.message.lines().next().unwrap_or_default();
        said = format!("Committed on {}: {subject} ({name}).", commit.branch);
    }
    if !done.left_out.is_empty() && done.commit.is_some() {
        said += &format!(
            " Not in the commit, because git ignores it: {}.",
            done.left_out.join(", ")
        );
    }
    for (who, files) in authors {
        said += &format!(
            " Not replaced, because {who} changed it meanwhile: {}.",
            files.join(", ")
        );
    }
    if !done.stays.is_empty() {
        let stay = if done.stays.len() == 1 {
            "stays"
        } else {
            "stay"
        };
        said += &format!(
            " Not deleted, because nothing could give it back: {} {stay}.",
            done.stays.join(", ")
        );
    }
    let left = c.pending.len() - done.applied.len() - done.conflicts.len() - done.stays.len();
    if left > 0 {
        said += &format!(" {} still waiting.", plural(left, "file"));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder and its copies, with `a.txt` in each.
    fn setup() -> (tempfile::TempDir, PathBuf, Copies) {
        let dir = tempfile::tempdir().unwrap();
        let (source, copies) = (dir.path().join("source"), Copies::new(dir.path().join("c")));
        fs::create_dir(&source).unwrap();
        fs::write(source.join("a.txt"), "one").unwrap();
        copies.create(Some(&source)).unwrap();
        (dir, source, copies)
    }

    #[test]
    fn a_file_the_user_changed_or_removed_meanwhile_is_a_conflict() {
        let (_dir, source, copies) = setup();
        fs::write(copies.work().join("a.txt"), "two").unwrap();
        let change = Change::new("a.txt", ChangeKind::Modified);
        assert!(!conflicts(&source, &copies, &change));
        fs::write(source.join("a.txt"), "two").unwrap();
        assert!(
            !conflicts(&source, &copies, &change),
            "the same change on both sides"
        );
        fs::write(source.join("a.txt"), "mine").unwrap();
        assert!(conflicts(&source, &copies, &change));
        fs::remove_file(source.join("a.txt")).unwrap();
        assert!(conflicts(&source, &copies, &change));
        fs::create_dir(source.join("a.txt")).unwrap();
        assert!(conflicts(&source, &copies, &change));
    }

    #[test]
    fn a_large_file_the_agent_never_saw_is_not_replaced() {
        let (_dir, source, copies) = setup();
        let large = fs::File::create(source.join("model.bin")).unwrap();
        large.set_len(200_000_000).unwrap();
        copies.refresh(source.to_str()).unwrap();
        fs::write(copies.work().join("model.bin"), "mine").unwrap();
        let change = Change::new("model.bin", ChangeKind::Added);
        assert!(conflicts(&source, &copies, &change));
    }

    #[test]
    fn nothing_is_written_through_a_link_out_of_the_folder() {
        let (dir, source, copies) = setup();
        let outside = dir.path().join("outside");
        fs::create_dir(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, source.join("link")).unwrap();
        assert!(conflicts(
            &source,
            &copies,
            &Change::new("link/new/x.txt", ChangeKind::Added)
        ));
        assert!(!conflicts(
            &source,
            &copies,
            &Change::new("new/folder/x.txt", ChangeKind::Added)
        ));
    }

    #[test]
    fn what_a_file_replaces_is_kept() {
        let (_dir, source, copies) = setup();
        fs::write(copies.work().join("a.txt"), "two").unwrap();
        let replaced = copies.replaced().join("now");
        put(
            &source,
            &copies,
            &replaced,
            &Change::new("a.txt", ChangeKind::Modified),
        )
        .unwrap();
        assert_eq!(fs::read_to_string(source.join("a.txt")).unwrap(), "two");
        assert_eq!(fs::read_to_string(replaced.join("a.txt")).unwrap(), "one");
        assert!(copies.pending().is_empty());
        fs::remove_file(copies.work().join("a.txt")).unwrap();
        put(
            &source,
            &copies,
            &replaced.join("2"),
            &Change::new("a.txt", ChangeKind::Deleted),
        )
        .unwrap();
        assert!(!source.join("a.txt").exists() && copies.pending().is_empty());
    }
}
