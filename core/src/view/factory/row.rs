//! The works of the factory, one line each, sorted by what they need.

use serde::Serialize;

use crate::conversation::{Conversation, Phase};
use crate::factory::agent::Agent;
use crate::factory::team::Team;
use crate::plan::Frame;
use crate::report::Outcome;
use crate::text::plural;
use crate::view::canvas::Face;
use crate::view::entry::{Project, urgency};
use crate::view::factory::Calendar;
use crate::view::job::{holder, works};
use crate::view::progress::{self, Mark};
use crate::view::standing::{Bucket, Sign, Standing, Tone};

/// How many of the works that are over are shown.
pub(super) const OVER: usize = 30;

/// Works at the same moment.
#[derive(Debug, PartialEq, Serialize)]
pub struct Lot {
    /// What they have in common.
    pub name: &'static str,
    /// The user is expected there.
    pub calls: bool,
    /// One line each.
    pub rows: Vec<Row>,
}

/// One work, or one wake-up to come.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Row {
    /// Its conversation, or the agent who will wake up.
    pub id: String,
    /// It has a page. A wake-up to come has none.
    pub opens: bool,
    /// What it is.
    pub title: String,
    /// Name of its project, "" without a folder.
    pub project: String,
    /// Who has it.
    pub face: Face,
    /// The workflow it follows, "" for none.
    pub flow: String,
    /// Who it goes through, and how far it is.
    pub chain: Vec<Hand>,
    /// How it is drawn.
    pub sign: Option<Sign>,
    /// How it calls.
    pub tone: Option<Tone>,
    /// Where it stands, or what it gave, in a few words.
    pub label: String,
    /// Since when it runs, 0 when it does not.
    pub since: f64,
    /// When it changed last, 0 when that says nothing.
    pub at: f64,
    /// What can be done from its line.
    pub can: Vec<Act>,
}

/// Someone a work goes through.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Hand {
    /// Who.
    pub face: Face,
    /// How far their part is.
    pub mark: Mark,
}

/// What can be done from a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    /// Stop it.
    Stop,
    /// Put it first in line.
    First,
    /// Take it out of the line, or of the list.
    Remove,
    /// Wake the agent up now.
    Run,
    /// Leave it there: nothing more is expected of the user.
    Aside,
    /// Give the task to someone.
    Give,
    /// Open the page of the task.
    Edit,
    /// Remove the task.
    Drop,
}

/// What a work needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// The user.
    You,
    /// Nothing: somebody is on it.
    Now,
    /// Its turn.
    Next,
    /// Nothing any more.
    Over,
}

impl Place {
    /// Reads it from a conversation.
    pub fn of(c: &Conversation) -> Self {
        match Standing::of(c).bucket {
            Bucket::Needs => Self::You,
            Bucket::Running if c.phase == Phase::Queued => Self::Next,
            Bucket::Running => Self::Now,
            Bucket::Finished | Bucket::Chat => Self::Over,
        }
    }
}

/// The works sorted by what they need, then the wake-ups to come. `held` when the sessions of the user go first.
pub(super) fn lots<'a>(
    works: &[&Conversation],
    agents: impl Iterator<Item = &'a Agent>,
    team: &Team,
    calendar: &Calendar,
    held: bool,
) -> Vec<Lot> {
    let at = |place| -> Vec<&Conversation> {
        works
            .iter()
            .filter(|c| Place::of(c) == place)
            .copied()
            .collect()
    };
    let (mut you, mut next, mut over) = (at(Place::You), at(Place::Next), at(Place::Over));
    you.sort_by(|a, b| {
        let rank = urgency(a.phase).cmp(&urgency(b.phase));
        rank.then(b.updated.total_cmp(&a.updated))
    });
    next.sort_by(|a, b| a.queued_at.total_cmp(&b.queued_at));
    over.sort_by(|a, b| b.updated.total_cmp(&a.updated));
    over.truncate(OVER);
    let line = next
        .iter()
        .enumerate()
        .map(|(at, c)| queued(c, at, team, held));
    let lot = |name, rows: Vec<Row>| Lot {
        name,
        calls: name == "For you",
        rows,
    };
    let lots = [
        lot("For you", you.iter().map(|c| waiting(c)).collect()),
        lot(
            "Working now",
            at(Place::Now).iter().map(|c| running(c)).collect(),
        ),
        lot("In line", line.collect()),
        lot(
            "Planned",
            agents
                .filter_map(|agent| planned(agent, calendar))
                .collect(),
        ),
        lot("Done", over.iter().map(|c| ended(c)).collect()),
    ];
    lots.into_iter()
        .filter(|lot| !lot.rows.is_empty())
        .collect()
}

/// What every line says.
pub(super) fn row(c: &Conversation) -> Row {
    let job = c.job.as_ref().filter(|_| c.is_work());
    let frame = c.frame.as_ref();
    let hand = |job: &crate::factory::job::Job, frame: &Frame| -> Vec<Hand> {
        let marks = progress::marks(c);
        let tasks = frame.tasks.iter().zip(marks);
        // What the user added at the end is not a step.
        tasks
            .filter(|(task, _)| {
                job.graph
                    .as_ref()
                    .is_some_and(|graph| graph.node(&task.id).is_some())
            })
            .map(|(task, mark)| Hand {
                face: Face::find(&job.team, &task.who),
                mark,
            })
            .collect()
    };
    Row {
        id: c.id.clone(),
        opens: true,
        title: c.title.clone(),
        project: c
            .source
            .as_deref()
            .map(|folder| Project::of(Some(folder)).label)
            .unwrap_or_default(),
        face: job.map(|_| holder(c)).unwrap_or_default(),
        flow: job.map(|job| job.name.clone()).unwrap_or_default(),
        chain: job
            .zip(frame)
            .map(|(job, frame)| hand(job, frame))
            .unwrap_or_default(),
        ..Row::default()
    }
}

/// One that waits for the user.
pub(super) fn waiting(c: &Conversation) -> Row {
    let standing = Standing::of(c);
    Row {
        sign: Some(standing.sign),
        tone: Some(standing.tone),
        label: standing.label,
        at: c.updated,
        // Files are decided on its page.
        can: (!c.undecided()).then_some(Act::Aside).into_iter().collect(),
        ..row(c)
    }
}

/// One that somebody is on.
pub(super) fn running(c: &Conversation) -> Row {
    let started = c.report.as_ref().map(|report| report.started);
    Row {
        sign: Some(Sign::Work),
        tone: Some(Tone::Running),
        label: Standing::of(c).label,
        since: started.filter(|_| works(c)).unwrap_or_default(),
        can: vec![Act::Stop],
        ..row(c)
    }
}

/// One in line, at its place in the line.
pub(super) fn queued(c: &Conversation, at: usize, team: &Team, held: bool) -> Row {
    let held_by = team.holds(c);
    let label = match at {
        _ if !held_by.is_empty() => held_by,
        _ if held => "Your sessions go first".into(),
        0 => "Next".into(),
        _ => "In line".into(),
    };
    let can = if at == 0 {
        vec![Act::Remove]
    } else {
        vec![Act::First, Act::Remove]
    };
    Row {
        label,
        can,
        sign: Some(Sign::Wait),
        ..row(c)
    }
}

/// One that is over: what it gave.
pub(super) fn ended(c: &Conversation) -> Row {
    let checks = c.job.as_ref().map_or(0, |job| job.checks);
    let said = c.report.as_ref().map(|report| match report.outcome {
        Outcome::Stopped => "Stopped",
        _ => report.summary.lines().next().unwrap_or("Finished"),
    });
    let said = said.unwrap_or("Discarded");
    let label = if checks > 0 {
        format!("{}: {said}", plural(checks + 1, "check"))
    } else {
        said.into()
    };
    Row {
        label,
        at: c.updated,
        can: vec![Act::Remove],
        ..row(c)
    }
}

/// A wake-up to come. `None` for who only works when asked.
pub(super) fn planned(agent: &Agent, calendar: &Calendar) -> Option<Row> {
    let next = calendar.get(&agent.id).filter(|_| agent.on)?;
    let project = match agent.projects.as_slice() {
        [] => String::new(),
        [one] => Project::of(Some(one)).label,
        all => plural(all.len(), "project"),
    };
    Some(Row {
        id: agent.id.clone(),
        title: agent.mission.clone(),
        project,
        face: Face::of(agent),
        label: next.clone(),
        can: vec![Act::Run],
        ..Row::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{Ending, Role};
    use crate::factory::job::Job;

    fn work(team: &Team) -> Conversation {
        let mut c = Conversation::new("c".into(), None, 0.0);
        let job = Job::through(&team.flows[0], &team.agents);
        c.enlist(job, Role::User, "do it", "do it".into(), 1.0);
        c
    }

    fn of(c: &Conversation, team: &Team, held: bool) -> Row {
        let mut lots = lots(&[c], [].into_iter(), team, &Calendar::new(), held);
        lots.remove(0).rows.remove(0)
    }

    #[test]
    fn a_line_says_why_it_waits() {
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        let c = work(&team);
        assert_eq!(of(&c, &team, false).label, "Next");
        assert_eq!(of(&c, &team, true).label, "Your sessions go first");
        team.agents[0].turn(false, 1.0).unwrap();
        assert_eq!(of(&c, &team, true).label, "Iris is paused");
        team.halted = true;
        assert_eq!(of(&c, &team, true).label, "The factory is paused");
        // An agent who left holds nothing.
        (team.halted, team.agents) = (false, Vec::new());
        assert_eq!(of(&c, &team, false).label, "Next");
    }

    #[test]
    fn a_line_shows_who_it_goes_through() {
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        let mut c = work(&team);
        c.begin_work(2.0);
        let row = of(&c, &team, false);
        let marks: Vec<Mark> = row.chain.iter().map(|hand| hand.mark).collect();
        assert_eq!(
            (marks.len(), marks[0], marks[1]),
            (5, Mark::Now, Mark::Todo)
        );
        assert_eq!((row.since, row.face.name.as_str()), (2.0, "Iris"));
    }

    #[test]
    fn what_is_over_says_what_it_gave() {
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        let mut c = work(&team);
        c.job.as_mut().unwrap().checks = 37;
        c.begin_work(2.0);
        let judged = Ending::Judged {
            passed: true,
            evidence: String::new(),
            removed: None,
        };
        c.end_work(judged, &["nothing to report".into()], 3.0);
        assert_eq!(of(&c, &team, false).label, "38 checks: nothing to report");
        c.discarded(4.0);
        c.job.as_mut().unwrap().checks = 0;
        assert_eq!(of(&c, &team, false).label, "Discarded");
    }
}
