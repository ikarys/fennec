//! Turns started from the UI: each runs on its own thread, reports through
//! the event log, and can be stopped. One turn at a time per session.

use crate::agent::ports::{ChildSessions, EventLog};
use crate::agent::turn::{Turn, compact_session, replay_turn, retry_turn, run_turn};
use crate::agent::workflow::{WorkflowEnv, WorkflowJob, answer_in_node, run_workflow};
use crate::changes::GitChanges;
use crate::config::Settings;
use crate::domain::attachment::Attachment;
use crate::domain::event::Event;
use crate::domain::queue;
use crate::domain::rule_approval::Choice;
use crate::domain::slash::{TurnInput, resolve};
use crate::notifier::{Notifier, NotifyingLog};
use crate::skills;
use crate::store::SqliteStore;
use crate::tools::LocalTools;
use crate::turn_build;
use crate::web::children::Children;
use crate::web::routes::model_routes;
use crate::worktree::{self, Worktree};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// Where a session's turns run: its worktree when it has one, the project's
/// directory otherwise.
#[derive(Clone)]
pub struct Place {
    pub workdir: PathBuf,
    pub worktree: Option<Worktree>,
}

impl Place {
    pub fn new(project_dir: &str, worktree: Option<Worktree>) -> Place {
        Place {
            workdir: worktree
                .as_ref()
                .map_or_else(|| PathBuf::from(project_dir), |wt| wt.workdir.clone()),
            worktree,
        }
    }
}

/// What a turn started from the UI does.
pub enum Job {
    /// A message typed in the composer (or the answer to a question).
    Input(TurnInput, Vec<Attachment>),
    /// The human replays one of their messages.
    Replay(String),
    /// The human retries a turn that ended in an error.
    Retry,
    /// A workflow run (start, answer, continue, resume, stop).
    Workflow(WorkflowJob),
    /// The human answered a rule approval.
    Approval {
        call_id: String,
        choice: Choice,
        rule_id: Option<i64>,
    },
    /// The human answered a waiver request.
    Waiver { call_id: String },
}

#[derive(Clone)]
pub struct Turns {
    settings: Settings,
    notifier: Arc<Notifier>,
    /// Sessions with a turn running, and the flag that stops it. Shared with
    /// each turn's thread, which removes its entry when it ends.
    running: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

impl Turns {
    pub fn new(settings: Settings, notifier: Arc<Notifier>) -> Turns {
        Turns {
            settings,
            notifier,
            running: Arc::default(),
        }
    }

    pub fn is_running(&self, session_id: &str) -> bool {
        crate::locks::lock(&self.running).contains_key(session_id)
    }

    /// Marks a session as running a turn, for route tests.
    #[cfg(test)]
    pub fn mark_running_for_test(&self, session_id: &str) {
        crate::locks::lock(&self.running).insert(session_id.to_string(), Arc::default());
    }

    /// A copy of the running map's keys, for the server-wide notice stream.
    pub fn running_ids(&self) -> HashSet<String> {
        crate::locks::lock(&self.running).keys().cloned().collect()
    }

    pub fn stop(&self, session_id: &str) {
        if let Some(flag) = crate::locks::lock(&self.running).get(session_id) {
            flag.store(true, Ordering::Relaxed);
        }
    }

    /// Records a queued message while the session's turn is running. The
    /// running lock is held while `add` appends, so a turn that ends in
    /// between cannot miss the queue: it either sees the message in
    /// `after_turn` or the call falls through to a normal start.
    pub fn enqueue(
        &self,
        session_id: &str,
        add: impl FnOnce() -> Result<(), String>,
    ) -> Result<bool, String> {
        let running = crate::locks::lock(&self.running);
        if running.contains_key(session_id) {
            add()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Starts a turn; refuses while one runs on the session.
    pub fn start(&self, session_id: &str, place: Place, job: Job) -> Result<(), String> {
        self.start_with(session_id, place, job, false)
    }

    /// `start`, with the human away when `autonomous` (`Turn::autonomous`),
    /// for this turn and the child sessions it runs.
    pub fn start_with(
        &self,
        session_id: &str,
        place: Place,
        job: Job,
        autonomous: bool,
    ) -> Result<(), String> {
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut running = crate::locks::lock(&self.running);
            if running.contains_key(session_id) {
                return Err("a turn is already running".into());
            }
            running.insert(session_id.to_string(), stop.clone());
        }
        let settings = self.settings.clone();
        let notifier = self.notifier.clone();
        let running = self.running.clone();
        let session_id = session_id.to_string();
        let turns = self.clone();
        std::thread::spawn(move || {
            let mut job = job;
            loop {
                // A panic in the turn (a tool, a parser) must not leave the
                // session running forever: its turn ends as cut, the loop goes on.
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run(
                        &settings,
                        &notifier,
                        &session_id,
                        &place,
                        &job,
                        &stop,
                        autonomous,
                    )
                }));
                match outcome {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => eprintln!("fennec: session {session_id}: {e}"),
                    Err(_) => {
                        eprintln!("fennec: session {session_id}: the turn panicked");
                        let ended = SqliteStore::open(&settings.db_path)
                            .and_then(|store| store.end_cut_turn(&session_id));
                        if let Err(e) = ended {
                            eprintln!("fennec: session {session_id}: ending the cut turn: {e}");
                        }
                        notifier.notify();
                    }
                }
                // Whatever the job did, what the agent wrote is recorded as
                // fennec's commits for the human to cherry-pick.
                if let Some(wt) = &place.worktree {
                    let message = format!("fennec: agent work in session {session_id}");
                    if let Err(e) = worktree::commit(wt, &message) {
                        report_commit_failure(&settings.db_path, &session_id, &e);
                        notifier.notify();
                    }
                }
                let mut running = crate::locks::lock(&running);
                match next_job(
                    &settings,
                    &notifier,
                    &session_id,
                    &place.workdir,
                    stop.load(Ordering::Relaxed),
                ) {
                    Ok(Some(next)) => {
                        drop(running);
                        job = next;
                    }
                    Ok(None) => {
                        running.remove(&session_id);
                        drop(running);
                        // Whoever waits for the turn to end (the ideas queue) wakes now.
                        notifier.notify();
                        resume_parent(&turns, &session_id, &place, autonomous);
                        break;
                    }
                    Err(e) => {
                        eprintln!("fennec: session {session_id}: queue: {e}");
                        running.remove(&session_id);
                        drop(running);
                        notifier.notify();
                        break;
                    }
                }
            }
        });
        Ok(())
    }
}

/// A workflow step's child session completed after the human answered its
/// question: the parent's run resumes on its own, in the same place (a child
/// shares its root session's place).
fn resume_parent(turns: &Turns, child_session_id: &str, place: &Place, autonomous: bool) {
    let store = match SqliteStore::open(&turns.settings.db_path) {
        Ok(store) => store,
        Err(e) => {
            eprintln!("fennec: session {child_session_id}: resuming its parent: {e}");
            return;
        }
    };
    match super::children::parent_to_resume(&store, child_session_id) {
        Ok(Some(parent)) => {
            let job = Job::Workflow(WorkflowJob::Resume);
            if let Err(e) = turns.start_with(&parent, place.clone(), job, autonomous) {
                eprintln!("fennec: session {child_session_id}: resuming {parent}: {e}");
            }
        }
        Ok(None) => {}
        Err(e) => eprintln!("fennec: session {child_session_id}: resuming its parent: {e}"),
    }
}

/// Opens the session's store, resolves its model choice and hands the turn
/// (and its tools) to `body`; the shared wiring lives in `turn_build`. `at`
/// is where the turn runs: its settings, notifier, workdir and autonomy;
/// `delegates` where its `delegate` calls run, None for no delegation.
pub(super) fn with_turn<R>(
    at: &Children,
    session_id: &str,
    stop: &AtomicBool,
    delegates: Option<&dyn ChildSessions>,
    body: impl FnOnce(&mut Turn, &LocalTools) -> Result<R, String>,
) -> Result<R, String> {
    let Children {
        settings,
        notifier,
        workdir,
        autonomous,
        delegated,
        delegations: _,
    } = *at;
    let store = SqliteStore::open(&settings.db_path)?;
    // A workflow's child sessions run on the model the human chose for the session.
    let (chosen, _) = model_routes::session_choice(&store, session_id)?;
    let (effort, _) = model_routes::session_effort(settings, &store, session_id)?;
    let mut on_event = |_: &Event| {};
    let mut options = turn_build::Options {
        notifier: Some(notifier),
        model_choice: chosen,
        effort_choice: effort,
        autonomous,
        delegated,
        on_event: &mut on_event,
        children: delegates,
    };
    turn_build::with_turn(
        settings,
        &store,
        session_id,
        workdir,
        stop,
        &mut options,
        body,
    )
}

fn run(
    settings: &Settings,
    notifier: &Notifier,
    session_id: &str,
    place: &Place,
    job: &Job,
    stop: &AtomicBool,
    autonomous: bool,
) -> Result<(), String> {
    let workdir = place.workdir.as_path();
    // The agent's work starts from the worktree's base; a plain checkout diffs against HEAD.
    let changes = GitChanges {
        dir: place.workdir.clone(),
        start: place
            .worktree
            .as_ref()
            .map_or_else(|| "HEAD".to_string(), |wt| wt.base.clone()),
    };
    let delegations = AtomicU32::new(0);
    let here = Children {
        settings,
        notifier,
        workdir,
        autonomous,
        delegated: false,
        delegations: None,
    };
    // A delegated agent runs with the human away: nobody answers its
    // questions or approvals, so it decides or is refused, never pauses.
    let delegates = Children {
        autonomous: true,
        delegated: true,
        delegations: Some(&delegations),
        ..here
    };
    with_turn(&here, session_id, stop, Some(&delegates), |turn, tools| {
        let env = WorkflowEnv {
            children: &here,
            commands: tools,
            changes: &changes,
        };
        match job {
            Job::Input(TurnInput::Prompt(prompt), attachments) => {
                run_turn(turn, prompt, attachments).map(|_| ())
            }
            Job::Input(TurnInput::Compact, _) => compact_session(turn).map(|_| ()),
            Job::Replay(message_id) => replay_turn(turn, message_id).map(|_| ()),
            Job::Retry => retry_turn(turn).map(|_| ()),
            Job::Workflow(workflow_job) => {
                run_workflow(turn, &env, workflow_job.clone()).map(|_| ())
            }
            Job::Approval {
                call_id,
                choice,
                rule_id,
            } => answer_in_node(turn, &env, |turn| {
                crate::agent::rule_approval::answer_approval(turn, call_id, *choice, *rule_id)
            })
            .map(|_| ()),
            Job::Waiver { call_id } => answer_in_node(turn, &env, |turn| {
                crate::agent::waiver::answer_waiver(turn, call_id)
            })
            .map(|_| ()),
        }
    })
}

/// The queued message that starts the next job once a turn ends, if any.
/// Called while the session's running lock is held, so a message queued in
/// the meantime is seen here and not lost.
fn next_job(
    settings: &Settings,
    notifier: &Notifier,
    session_id: &str,
    workdir: &Path,
    stopped: bool,
) -> Result<Option<Job>, String> {
    let store = SqliteStore::open(&settings.db_path)?;
    let events = store.events(session_id)?;
    let log = NotifyingLog {
        log: &store,
        notifier,
    };
    let drain = |queue_id: String| log.append(session_id, &Event::QueueDrained { queue_id });
    match queue::after_turn(&events, stopped) {
        queue::AfterTurn::Idle | queue::AfterTurn::Hold => Ok(None),
        queue::AfterTurn::Cancel(ids) => {
            for id in ids {
                log.append(session_id, &Event::QueueCancelled { queue_id: id })?;
            }
            Ok(None)
        }
        queue::AfterTurn::Start(q) => {
            drain(q.queue_id)?;
            let input = resolve(&q.content, &skills::discover(workdir));
            Ok(Some(Job::Input(input, Vec::new())))
        }
        queue::AfterTurn::Answer(q) => {
            drain(q.queue_id)?;
            Ok(Some(Job::Workflow(WorkflowJob::AgentInput {
                prompt: q.content,
                attachments: Vec::new(),
            })))
        }
    }
}

/// A failed commit leaves the agent's work out of its branch, so nothing is
/// offered for integration: the human reads why in the session, not on stderr.
fn report_commit_failure(db_path: &Path, session_id: &str, error: &str) {
    eprintln!("fennec: session {session_id}: commit: {error}");
    let event = Event::ChatError {
        error: format!(
            "fennec could not commit the agent's work, so nothing can be integrated yet. Fix the cause (often a missing git user.name or user.email), then send a message: the work is committed when the next turn ends. git said: {error}"
        ),
        recoverable: false,
    };
    let logged = SqliteStore::open(db_path)
        .map_err(|e| e.to_string())
        .and_then(|store| store.append(session_id, &event));
    if let Err(e) = logged {
        eprintln!("fennec: session {session_id}: logging the commit failure: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::id::new_id;

    #[test]
    fn a_failed_commit_without_a_git_identity_is_shown_in_the_session() {
        let base = std::env::temp_dir().join(format!("fennec-commit-{}", new_id()));
        let repo = base.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let git = |args: &[&str]| crate::git::run(&repo, args, None).unwrap();
        git(&["init", "-q"]);
        // An empty identity fails like a missing one, whatever the machine's global config.
        git(&["config", "user.name", ""]);
        git(&["config", "user.email", ""]);
        std::fs::write(repo.join("work.txt"), "agent work").unwrap();
        let worktree = Worktree {
            workdir: repo.clone(),
            path: repo.clone(),
            branch: "fennec/s".to_string(),
            base: "refs/fennec/base/s".to_string(),
            origin: "refs/fennec/origin/s".to_string(),
        };
        let error = worktree::commit(&worktree, "agent work").unwrap_err();

        let db_path = base.join("fennec.db");
        let store = SqliteStore::open(&db_path).unwrap();
        let project = store.project_for(&repo.to_string_lossy()).unwrap();
        let session = store.create_session(&project, "t").unwrap();
        report_commit_failure(&db_path, &session, &error);
        let events = store.events(&session).unwrap();
        assert!(
            events.iter().any(|event| matches!(
                event,
                Event::ChatError { error: shown, recoverable: false }
                    if shown.contains("could not commit") && shown.contains(&error)
            )),
            "{events:?}"
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
