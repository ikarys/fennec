//! What the page of a work of the factory, or of a session with a team, shows of who does what.

use serde::Serialize;

use crate::conversation::{Conversation, Phase};
use crate::factory::graph::ME;
use crate::view::canvas::{Canvas, Face};
use crate::view::steps::Work;

/// Who has a work, and what each one did.
#[derive(Debug, PartialEq, Serialize)]
pub struct JobView<'a> {
    /// Who has it now.
    pub face: Face,
    /// The workflow it follows, "" for none.
    pub flow: &'a str,
    /// How far it is, on its workflow.
    pub canvas: Option<Canvas<'a>>,
    /// What each one did, the first first.
    pub trail: Vec<Turn<'a>>,
}

/// What someone did when their turn came.
#[derive(Debug, PartialEq, Serialize)]
pub struct Turn<'a> {
    /// Who.
    pub face: Face,
    /// The part it was for, "" for a step done once.
    pub about: &'a str,
    /// It was handed on.
    pub ok: bool,
    /// Who got it back, "" when it was handed on.
    pub back: String,
    /// What was done, or what was wrong.
    pub note: &'a str,
    /// Seconds spent, 0 for the user.
    pub took: f64,
    /// What was done, step by step: with the last turn of who did it several times.
    pub work: Option<Work>,
}

impl<'a> JobView<'a> {
    /// Reads it from a conversation. `None` for a session its own agent does.
    pub fn of(c: &'a Conversation) -> Option<Self> {
        let job = c.job.as_ref()?;
        let graph = job.graph.as_ref();
        let last = |at: usize| {
            let pass = &job.trail[at];
            let mut later = job.trail[at + 1..].iter();
            pass.who != ME && !later.any(|next| next.step == pass.step && next.who != ME)
        };
        let work = |at: usize| Work::of(c.did.get(&job.trail[at].step).filter(|_| last(at))?);
        let trail = job.trail.iter().enumerate().map(|(at, pass)| Turn {
            face: Face::find(&job.team, &pass.who),
            about: job.title_of(job.part_of(&pass.step)).unwrap_or_default(),
            ok: pass.ok,
            back: graph
                .and_then(|graph| graph.node(pass.back.first()?))
                .map(|node| Face::find(&job.team, &node.who).name)
                .unwrap_or_default(),
            note: &pass.note,
            took: pass.took,
            work: work(at),
        });
        Some(Self {
            face: holder(c),
            flow: &job.name,
            canvas: Canvas::live(job, c.frame.as_ref(), works(c)),
            trail: trail.collect(),
        })
    }
}

/// Somebody is on it now.
pub(super) fn works(c: &Conversation) -> bool {
    c.phase == Phase::Working
}

/// Who has a work now: whose turn it is, else who did something last.
pub(super) fn holder(c: &Conversation) -> Face {
    let Some(job) = &c.job else {
        return Face::default();
    };
    let last = job.trail.last().map_or("", |pass| pass.who.as_str());
    let turn = job.turn(c.frame.as_ref());
    Face::find(&job.team, if turn.is_empty() { last } else { turn })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{Ending, Role};
    use crate::factory::job::Job;
    use crate::factory::team::Team;
    use crate::report::{ItemResult, ItemStatus};
    use crate::view::progress::Mark;

    #[test]
    fn a_work_shows_who_has_it_and_what_was_sent_back() {
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        let mut c = Conversation::new("c".into(), None, 0.0);
        assert_eq!(JobView::of(&c), None);
        let job = Job::through(&team.flows[1], &team.agents);
        c.enlist(job, Role::User, "a bug", "a bug".into(), 1.0);
        c.begin_work(2.0);
        let taken = |c: &Conversation| -> Vec<usize> {
            let links = JobView::of(c).unwrap().canvas.unwrap().links;
            links.iter().map(|link| link.taken).collect()
        };
        assert_eq!(taken(&c).iter().sum::<usize>(), 1);
        let mark = |c: &Conversation, id: &str| {
            let view = JobView::of(c).unwrap();
            let steps = view.canvas.unwrap().steps;
            steps
                .into_iter()
                .find(|step| step.node.id == id)
                .unwrap()
                .mark
        };
        assert_eq!(
            (mark(&c, "s1"), mark(&c, "s2")),
            (Some(Mark::Now), Some(Mark::Todo))
        );
        c.frame.as_mut().unwrap().tasks[0].status = ItemStatus::Done.of_task();
        let ended = |status, note: &str| ItemResult {
            status,
            summary: note.into(),
            ..ItemResult::default()
        };
        c.hand_on("s1", &ended(ItemStatus::Done, "fixed"), 5.0);
        assert_eq!(taken(&c).iter().sum::<usize>(), 2);
        c.hand_on("s2", &ended(ItemStatus::Refused, "still there"), 9.0);
        let view = JobView::of(&c).unwrap();
        assert_eq!((view.face.name.as_str(), view.flow), ("Sam", "Quick fix"));
        assert_eq!(
            (view.trail[1].back.as_str(), view.trail[1].note),
            ("Sam", "still there")
        );
        assert_eq!(mark(&c, "start"), None);
        let sent = JobView::of(&c).unwrap().canvas.unwrap().links;
        let sent = sent.iter().find(|link| link.edge.back).unwrap();
        assert_eq!(serde_json::to_value(sent).unwrap()["taken"], 1);
        c.end_work(Ending::Stopped, &[], 10.0);
        assert_eq!(mark(&c, "s1"), Some(Mark::Todo));
    }

    #[test]
    fn what_was_done_for_a_step_is_with_the_last_turn_of_who_did_it() {
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        let mut c = Conversation::new("c".into(), None, 0.0);
        let job = Job::through(&team.flows[1], &team.agents);
        c.enlist(job, Role::User, "a bug", "a bug".into(), 1.0);
        for step in ["s1", "s2", "s1"] {
            c.keep_steps(step, vec![crate::step::Step::Name("read a".into())]);
            let done = ItemResult {
                status: ItemStatus::Done,
                ..ItemResult::default()
            };
            c.hand_on(step, &done, 2.0);
        }
        let trail = JobView::of(&c).unwrap().trail;
        let rows = trail
            .iter()
            .map(|turn| turn.work.as_ref().map(|work| work.rows.len()));
        assert_eq!(rows.collect::<Vec<_>>(), [None, Some(1), Some(2)]);
    }
}
