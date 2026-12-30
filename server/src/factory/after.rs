//! What a work that ended changes for the factory.

use std::path::Path;

use fennec_core::conversation::{Conversation, Phase};
use fennec_core::text::shorten;

use crate::error::Result;
use crate::factory::works;
use crate::fennec::Fennec;
use crate::review::git::Repository;

/// Longest reason kept by an agent that rests.
const WHY_WIDTH: usize = 160;

/// Teaches an agent how the work it woke up for ended, and forgets the one before when neither left anything to decide.
pub fn ended(app: &Fennec, id: &str) -> Result<()> {
    let c = app.store.get(id)?;
    let Some(job) = c.job.as_ref().filter(|job| job.woke) else {
        return Ok(());
    };
    let failed = c.phase == Phase::OffTrack;
    if failed || matches!(c.phase, Phase::Done | Phase::Chat) {
        let why = c.report.as_ref().map(|report| report.evidence.as_str());
        let why = shorten(why.unwrap_or_default(), WHY_WIDTH);
        app.factory.change(|team| {
            // Who left the team has nothing to learn.
            if let Ok(agent) = team.agent_mut(&job.who) {
                agent.learn(failed, &why);
            }
            Ok(())
        })?;
    }
    if !c.quiet() {
        return Ok(());
    }
    let same = |old: &Conversation| {
        let theirs = old.job.as_ref().map(|job| &job.who);
        old.id != id && old.quiet() && old.source == c.source && theirs == Some(&job.who)
    };
    for old in app.store.works().into_iter().filter(same) {
        let checks = old.job.map_or(0, |job| job.checks);
        // Counted before it goes: cut in between, it is counted twice rather than lost.
        app.store.update(id, |c| {
            c.job.iter_mut().for_each(|job| job.checks += checks + 1);
        })?;
        works::remove(app, &old.id)?;
    }
    Ok(())
}

/// Takes note of a commit made of a work, so that it does not wake up who made it. Nobody at all when no user saw it.
pub fn committed(app: &Fennec, c: &Conversation, seen_by_user: bool) -> Result<()> {
    let (Some(job), Some(source)) = (&c.job, &c.source) else {
        return Ok(());
    };
    let Some(repo) = Repository::of(Path::new(source)) else {
        return Ok(());
    };
    let (head, before) = (repo.head(), repo.parent());
    app.factory.change(|team| {
        for agent in &mut team.agents {
            let told = !seen_by_user || job.agent(&agent.id).is_some();
            // Who missed other commits still has to look at them.
            let seen = agent.seen.get_mut(source).filter(|seen| **seen == before);
            if let Some(seen) = seen.filter(|_| told) {
                seen.clone_from(&head);
            }
        }
        Ok(())
    })
}
