//! Wakes the agents up: at their time, or when their projects have new commits.

use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use fennec_core::conversation::{Conversation, Phase};
use fennec_core::factory::agent::{Agent, Wake};
use fennec_core::view::standing::{Bucket, Standing};

use crate::error::Result;
use crate::factory::{clock, works};
use crate::fennec::Fennec;
use crate::review::git::Repository;
use crate::store::now;

/// Time between two looks at the clock and at the projects.
const PULSE: Duration = Duration::from_secs(5);

/// Wakes them up for the life of the program.
pub fn run(app: &Arc<Fennec>) {
    loop {
        thread::sleep(PULSE);
        // An error means that the team cannot be written: the next look tries again.
        let _ = look(app, now());
    }
}

/// Wakes up everyone whose moment has come. Nobody while the factory is paused.
pub fn look(app: &Fennec, now: f64) -> Result<()> {
    let team = app.factory.read();
    let clocked = |agent: &&Agent| agent.on && agent.wake != Wake::Work;
    if team.halted || !team.agents.iter().any(|agent| clocked(&agent)) {
        return Ok(());
    }
    let under_way = app.store.works();
    for agent in team.agents.iter().filter(clocked) {
        let free = |project: &&str| !under_way.iter().any(|c| holds(c, agent, project));
        if agent.wake == Wake::Commit {
            for project in agent.projects.iter().map(String::as_str).filter(free) {
                commits(app, agent, project)?;
            }
        } else if clock::due(agent, &clock::local(now)) {
            // Written first: whatever happens next, it does not wake up again for the same time.
            app.factory.change(|team| {
                team.agent_mut(&agent.id)?.woken = now;
                Ok(())
            })?;
            for project in works::places(agent).into_iter().filter(free) {
                let goal = agent.mission.clone();
                start(app, agent, project, agent.wake.label(), goal)?;
            }
        }
    }
    Ok(())
}

/// Whether a work an agent woke up for keeps it from waking up again there: it is not over, or waits for the user.
///
/// One that went wrong does not: failing again is what puts the agent to rest.
fn holds(c: &Conversation, agent: &Agent, project: &str) -> bool {
    let own = c
        .job
        .as_ref()
        .is_some_and(|job| job.woke && job.who == agent.id);
    own && c.source.as_deref().unwrap_or_default() == project
        && c.phase != Phase::OffTrack
        && matches!(Standing::of(c).bucket, Bucket::Needs | Bucket::Running)
}

/// Wakes an agent up when a project has commits it does not know. The first look only takes note.
fn commits(app: &Fennec, agent: &Agent, project: &str) -> Result<()> {
    let Some(repo) = Repository::of(Path::new(project)) else {
        return Ok(());
    };
    let head = repo.head();
    let seen = agent.seen.get(project).map_or("", String::as_str);
    if head.is_empty() || head == seen {
        return Ok(());
    }
    app.factory.change(|team| {
        let agent = team.agent_mut(&agent.id)?;
        agent.seen.insert(project.into(), head.clone());
        Ok(())
    })?;
    // Another branch, or a history written again, is not a new commit.
    match repo.since(seen).filter(|_| !seen.is_empty()) {
        Some(log) if !log.is_empty() => {
            let goal = format!("{}\n\nCommits since the last time:\n{log}", agent.mission);
            start(app, agent, project, &format!("New commits:\n{log}"), goal)
        }
        _ => Ok(()),
    }
}

/// Starts a work. A folder that is gone counts as a failure.
fn start(app: &Fennec, agent: &Agent, project: &str, why: &str, goal: String) -> Result<()> {
    let Err(error) = works::wake(app, agent, project, why, goal) else {
        return Ok(());
    };
    app.factory.change(|team| {
        team.agent_mut(&agent.id)?.learn(true, &error.message);
        Ok(())
    })?;
    app.store.events.arranged();
    Ok(())
}
