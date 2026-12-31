//! The works of the factory: given by the user, or by an agent that woke up.

use std::path::{Path, PathBuf};

use fennec_core::conversation::{Conversation, Phase, Role};
use fennec_core::factory::agent::Agent;
use fennec_core::factory::job::Job;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::store::now;
use crate::workspace::folders;

/// What the user reads when an agent is told to do its mission now.
const RUN_NOW: &str = "Run it now";

/// Gives work to an agent or to a workflow, on a folder or on nothing. Gives the id of the work.
pub fn give(app: &Fennec, to: &str, project: &str, text: &str) -> Result<String> {
    if text.trim().is_empty() {
        return Err(ApiError::invalid("Say what to do first"));
    }
    let team = app.factory.read();
    let job = if let Ok(flow) = team.flow(to) {
        if flow.graph.steps().is_empty() {
            return Err(ApiError::busy("This workflow has no step yet"));
        }
        Job::through(flow, &team.agents)
    } else {
        Job::alone(awake(team.agent(to)?)?, false)
    };
    let source = folder(app, project)?;
    begin(
        app,
        job,
        source.as_deref(),
        Role::User,
        text,
        text.trim().into(),
    )
}

/// Has an agent do its mission now, in each of its projects.
pub fn run_now(app: &Fennec, id: &str) -> Result<()> {
    let team = app.factory.read();
    let agent = awake(team.agent(id)?)?;
    let sources = places(agent)
        .into_iter()
        .map(|project| folder(app, project));
    // All of them or none: asking again must not start the same work twice.
    for source in sources.collect::<Result<Vec<_>>>()? {
        let job = Job::alone(agent, false);
        let goal = agent.mission.clone();
        begin(app, job, source.as_deref(), Role::User, RUN_NOW, goal)?;
    }
    Ok(())
}

/// Starts a work in a folder of the user, "" for none.
pub fn wake(app: &Fennec, agent: &Agent, project: &str, why: &str, goal: String) -> Result<String> {
    let source = folder(app, project)?;
    let job = Job::alone(agent, true);
    begin(app, job, source.as_deref(), Role::System, why, goal)
}

/// Puts a work first in line, among the ones of the factory.
pub fn first(app: &Fennec, id: &str) -> Result<()> {
    let works = app.store.works();
    let line = works.iter().filter(|c| c.phase == Phase::Queued);
    let head = line.map(|c| c.queued_at).fold(f64::INFINITY, f64::min);
    app.store.change(id, |c| {
        if c.job.is_none() || c.phase != Phase::Queued {
            return Err(ApiError::busy("this work is no longer in line"));
        }
        c.queued_at = head - 1.0;
        Ok(())
    })
}

/// Removes a work and its copies. What runs is stopped first, by the user.
pub fn remove(app: &Fennec, id: &str) -> Result<()> {
    let over = |c: &Conversation| {
        if c.job.is_none() {
            return Err(ApiError::invalid("this is not a work of the factory"));
        }
        if c.busy || c.phase == Phase::Working {
            return Err(ApiError::busy("it is under way: stop it first"));
        }
        Ok(())
    };
    over(&app.store.get(id)?)?;
    // Before its files: what still runs would write some again.
    app.apps.stop(id);
    app.store.remove(id, over)?;
    app.store.events.arranged();
    Ok(())
}

/// The projects of an agent, one empty name for none.
pub fn places(agent: &Agent) -> Vec<&str> {
    if agent.projects.is_empty() {
        vec![""]
    } else {
        agent.projects.iter().map(String::as_str).collect()
    }
}

/// Refuses an agent that rests.
fn awake(agent: &Agent) -> Result<&Agent> {
    if agent.on {
        Ok(agent)
    } else {
        Err(ApiError::busy(format!("{} takes no work now", agent.name)))
    }
}

/// A folder of the user, `None` for "".
pub fn folder(app: &Fennec, project: &str) -> Result<Option<PathBuf>> {
    let project = Some(project.trim()).filter(|project| !project.is_empty());
    project
        .map(|text| folders::open(&app.config.home, text))
        .transpose()
}

/// Puts a new work in line, and tells the pages.
fn begin(
    app: &Fennec,
    job: Job,
    source: Option<&Path>,
    role: Role,
    said: &str,
    goal: String,
) -> Result<String> {
    let enlist = |c: &mut Conversation| c.enlist(job, role, said, goal, now());
    let id = app.store.make(source, enlist)?.id;
    app.store.events.arranged();
    Ok(id)
}
