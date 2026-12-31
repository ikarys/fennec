//! A team lent to a session: it takes the plan the user approved, does it part by part, and gives the place back.

use serde::Deserialize;

use crate::conversation::{Conversation, Message, Phase, Refused, Role};
use crate::factory::agent::Agent;
use crate::factory::graph::{END, Graph, ME};
use crate::factory::job::{APPROVE, Job, Pass};
use crate::factory::team::Workflow;
use crate::plan::{MAX_TASKS, Task, TaskStatus};
use crate::prompts;

/// What the user means when they send a part back without a word.
const OTHERWISE: &str = "The user wants another version of it.";

/// A part of a result that the user sends back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Redo {
    /// Its id, "" for a work in one piece.
    pub part: String,
    /// What to change, "" for just another version.
    pub why: String,
}

/// What one part is called, when nobody gave it a name.
fn named(part: &str) -> &str {
    if part.is_empty() { "part" } else { part }
}

impl Workflow {
    /// What one part is called.
    pub fn part_name(&self) -> &str {
        named(&self.part)
    }

    /// What to tell who writes the plan of a work that will follow it.
    pub fn asks(&self, agents: &[Agent]) -> String {
        let part = self.part_name();
        let steps = self.graph.steps().into_iter().map(|step| {
            let agent = agents.iter().find(|agent| agent.id == step.who);
            let who = agent.map_or("the user".into(), |agent| {
                format!("{} ({})", agent.name, agent.role)
            });
            let each = if step.each {
                format!(", once for each {part}")
            } else {
                String::new()
            };
            format!("- {who}: {}{each}\n", step.does)
        });
        let parts = if self.graph.repeats() {
            format!(
                "Here \"tasks\" are the {part}s, whatever their number, up to {MAX_TASKS}: one task per {part}, in their order, \
                 and none for the steps done once. For each, title: a few words; proof: all that this {part} must hold, \
                 complete enough to make it from there and from the brief alone; after: only the {part}s it cannot be made \
                 without, empty when they do not need each other.\n"
            )
        } else {
            "Leave \"tasks\" empty: the steps are the tasks.\n".into()
        };
        let settle = if self.settle.is_empty() {
            String::new()
        } else {
            format!(
                "Settle with the user, in \"questions\", what the conversation does not say yet of this: {}\n",
                self.settle
            )
        };
        let steps: String = steps.collect();
        let values = [
            ("flow", self.name.as_str()),
            ("steps", &steps),
            ("parts", &parts),
            ("settle", &settle),
        ];
        prompts::fill(prompts::FLOW, &values)
    }
}

impl Job {
    /// What one part is called.
    pub fn part_name(&self) -> &str {
        named(&self.part)
    }

    /// The part a step is about, "" for a step done once.
    pub fn part_of(&self, step: &str) -> &str {
        let node = self.graph.as_ref().and_then(|graph| graph.node(step));
        node.map_or("", |node| &node.part)
    }

    /// The title of a part.
    pub(crate) fn title_of(&self, part: &str) -> Option<&str> {
        let mut parts = self.parts.iter();
        let found = parts.find(|one| one.id == part);
        found.map(|part| part.title.as_str())
    }

    /// Tells who does a step for one part that the others are not theirs. "" for a step done once.
    pub(super) fn scope(&self, part: &str) -> String {
        if self.parts.is_empty() {
            return String::new();
        }
        let Some(title) = self.title_of(part) else {
            return format!(
                "This step is done once. Each {} of the plan has steps of its own: do only what this step says, and make \
                 none of them here.\n",
                self.part_name()
            );
        };
        format!(
            "This step is done once for each {}. You do it for this one only: {title}. Leave the others as they are.\n",
            self.part_name()
        )
    }

    /// Tells who looks at all the parts how to name the ones it refuses.
    pub(super) fn named_parts(&self) -> String {
        let name = self.part_name();
        let parts = self.parts.iter();
        let parts: Vec<String> = parts
            .map(|part| format!("{} ({})", part.id, part.title))
            .collect();
        format!(
            "Only what you name is done again. Add to a refusal \"parts\": [\"the id of each {name} that is wrong\"], among: \
             {}.\n",
            parts.join(", ")
        )
    }

    /// The first steps of these parts. Without parts, the last step that makes something.
    fn starts(&self, parts: &[String]) -> Vec<String> {
        let Some(graph) = &self.graph else {
            return Vec::new();
        };
        let steps = graph.steps();
        if self.parts.is_empty() {
            let makes = |who: &str| self.agent(who).is_some_and(|agent| agent.may.write);
            let maker = steps.iter().rfind(|step| makes(&step.who));
            return maker.map(|step| step.id.clone()).into_iter().collect();
        }
        let part = |id: &str| graph.node(id).map_or("", |node| node.part.as_str());
        let first = steps.iter().filter(|step| {
            let own = step.part.as_str();
            parts.iter().any(|part| part == own)
                && !graph
                    .prev(&step.id)
                    .iter()
                    .any(|before| part(before) == own)
        });
        first.map(|step| step.id.clone()).collect()
    }

    /// What the team did last at each step that makes something, one line each.
    fn told_steps(&self) -> String {
        let steps = self.graph.as_ref().map(Graph::steps).unwrap_or_default();
        let done = steps.iter().filter_map(|step| {
            let agent = self.agent(&step.who).filter(|agent| agent.may.write)?;
            let mut passes = self.trail.iter();
            let pass = passes.rfind(|pass| pass.step == step.id && pass.ok)?;
            let about = self.title_of(&step.part).unwrap_or(&step.does);
            Some(format!("- {}, {about}: {}\n", agent.name, pass.note))
        });
        done.collect()
    }
}

impl Conversation {
    /// The user approves the plan, and a team does it. The team and its workflow are copied: a change there disturbs nothing.
    pub fn lend(&mut self, flow: &Workflow, agents: &[Agent], now: f64) -> Result<(), Refused> {
        if flow.graph.steps().is_empty() {
            return Err(Refused("this workflow has no step yet"));
        }
        self.approve(now)?;
        let mut job = Job::through(flow, agents);
        job.session = true;
        self.job = Some(job);
        Ok(())
    }

    /// A team is lent to this session.
    pub fn lent(&self) -> Option<&Job> {
        self.job.as_ref().filter(|job| job.session)
    }

    /// Whether a task gave something: in a team lent to a session, what those who only read say of it is not a result.
    pub(crate) fn made(&self, task: &Task) -> bool {
        let agent = self.lent().and_then(|job| job.agent(&task.who));
        agent.is_none_or(|agent| agent.may.write)
    }

    /// The user did not say yet that the result of the team is good: nothing goes further without them.
    pub fn unread_result(&self) -> bool {
        self.lent().is_some_and(|job| !job.agreed)
    }

    /// The user stopped the team before its end.
    pub fn unfinished(&self) -> bool {
        let started = self.lent().is_some_and(|job| job.drawn.is_some());
        let left = self
            .frame
            .as_ref()
            .is_some_and(|frame| !frame.all_settled());
        started && left && self.phase == Phase::Chat
    }

    /// The team they stopped takes its work up again, where it was.
    pub fn take_up(&mut self, now: f64) -> Result<(), Refused> {
        self.at_rest()?;
        if !self.unfinished() {
            return Err(Refused("no team was stopped here"));
        }
        self.enqueue(now);
        Ok(())
    }

    /// Takes the team back from a work that never started: its plan waits for the user again.
    pub(crate) fn take_back_team(&mut self) {
        if self.lent().is_some() {
            self.flow = self.job.take().map(|job| job.flow).unwrap_or_default();
        }
    }

    /// Puts the steps of the workflow in place of the tasks of the plan, once, when the work starts.
    pub(crate) fn spread(&mut self) {
        let (Some(job), Some(frame)) = (&mut self.job, &mut self.frame) else {
            return;
        };
        if !job.session {
            return;
        }
        job.told = false;
        // Their yes to the last step was a yes to the whole: there is nothing left to do.
        job.agreed &= frame.all_settled();
        if job.drawn.is_some() {
            return;
        }
        let drawn = job.graph.take().unwrap_or_default();
        let parts = std::mem::take(&mut frame.tasks);
        if drawn.repeats() {
            job.parts = parts;
        }
        job.graph = Some(drawn.unroll(&job.parts));
        job.drawn = Some(drawn);
        let steps = job.plan(String::new());
        frame.tasks = steps.tasks;
        if frame.check.is_empty() {
            frame.check = steps.check;
        }
    }

    /// Whether the result of a team is in front of the user, to keep it or to send parts of it back: at its end, or at a
    /// step that looks at all the parts and waits for their word.
    pub fn to_decide(&self) -> bool {
        let Some(job) = self.lent() else {
            return false;
        };
        match self.phase {
            Phase::Done | Phase::OffTrack => !job.agreed,
            Phase::Blocked => self.awaited().is_some_and(|(step, _)| {
                let about = |id: &String| !job.part_of(id).is_empty();
                let mut graph = job.graph.iter();
                !about(&step) && graph.any(|graph| graph.before(&step).iter().any(about))
            }),
            _ => false,
        }
    }

    /// The user has nothing to send back.
    pub fn agree(&mut self, now: f64) -> Result<(), Refused> {
        self.at_rest()?;
        if !self.to_decide() {
            return Err(Refused("there is no result to look at now"));
        }
        if self.phase == Phase::Blocked {
            self.decide(APPROVE, now);
        } else if let Some(job) = &mut self.job {
            job.agreed = true;
        }
        Ok(())
    }

    /// Sends parts of the result back, each with what to change. The others stay as they are.
    pub fn redo(&mut self, wanted: &[Redo], now: f64) -> Result<(), Refused> {
        self.at_rest()?;
        let nothing = Refused("pick what to do again first");
        let job = self.lent().ok_or(nothing)?;
        let known = |one: &&Redo| {
            // Without parts, there is only the whole to do again.
            (job.parts.is_empty() && one.part.is_empty()) || job.title_of(&one.part).is_some()
        };
        let wanted: Vec<&Redo> = wanted.iter().filter(known).collect();
        if wanted.is_empty() {
            return Err(nothing);
        }
        if !self.to_decide() {
            return Err(Refused("there is no result to look at now"));
        }
        let asked = self.awaited().filter(|_| self.phase == Phase::Blocked);
        let asked = asked.map(|(step, _)| step);
        let (Some(job), Some(frame)) = (&mut self.job, &mut self.frame) else {
            return Err(nothing);
        };
        let mut said = Vec::new();
        for Redo { part, why } in wanted {
            let why = Some(why.trim()).filter(|why| !why.is_empty());
            let parts = std::slice::from_ref(part);
            let back = asked.as_ref().map(|step| job.returns(step, parts));
            let back = back.filter(|back| !back.is_empty());
            let back = back.unwrap_or_else(|| job.starts(parts));
            job.undo(frame, &back);
            let title = job.title_of(part).map(|title| format!("{title}: "));
            said.push(title.unwrap_or_default() + why.unwrap_or("do it again"));
            // One for each: who does a part again only reads what is said of it.
            job.trail.push(Pass {
                step: asked.clone().unwrap_or_else(|| END.into()),
                who: ME.into(),
                note: why.unwrap_or(OTHERWISE).into(),
                back,
                ..Pass::default()
            });
        }
        if let Some(step) = &asked
            && let Some(task) = frame.task_mut(step)
        {
            // Their own step asks again, whatever it was drawn after.
            task.status = TaskStatus::Todo;
            task.options.clear();
        }
        self.enqueue(now);
        self.messages
            .push(Message::new(Role::User, said.join("\n"), now));
        Ok(())
    }

    /// A task of a team waits for the answer to another one. Parts are apart: what blocks one lets the others go on. The
    /// user is called for one thing at a time.
    pub fn held(&self, task: &Task) -> bool {
        let (Some(job), Some(frame)) = (&self.job, &self.frame) else {
            return false;
        };
        let part = |id: &str| job.part_of(id);
        let blocked = |one: &&Task| one.status == TaskStatus::Blocked;
        let own = part(&task.id);
        frame.tasks.iter().filter(blocked).any(|one| {
            let other = part(&one.id);
            task.who == ME || own.is_empty() || other.is_empty() || own == other
        })
    }

    /// Who reads what a step gives, right after it, and may send it back: nobody else has to. For the whole work, "" as the
    /// step, who read it last.
    pub fn read_by(&self, step: &str) -> Option<&str> {
        let job = self.job.as_ref()?;
        let graph = job.graph.as_ref()?;
        let reads = |id: &String| {
            let back = graph
                .backs_of(id)
                .any(|back| step.is_empty() || back == step);
            let whole = !step.is_empty() || job.part_of(id).is_empty();
            let node = graph.node(id).filter(|_| back && whole)?;
            let agent = job.agent(&node.who);
            let reader = agent.is_none_or(|agent| !agent.may.write);
            reader.then(|| job.name_of(&node.who))
        };
        if step.is_empty() {
            graph.prev(END).iter().find_map(reads)
        } else {
            graph.next(step).iter().find_map(reads)
        }
    }

    /// The tasks someone on this one has to know of: the ones of its part, and those done once.
    pub fn around(&self, task: &str) -> Vec<&Task> {
        let tasks = self.frame.iter().flat_map(|frame| &frame.tasks);
        let part = |id: &str| self.job.as_ref().map_or("", |job| job.part_of(id));
        let own = part(task);
        let near = |one: &&Task| part(&one.id).is_empty() || part(&one.id) == own;
        tasks.filter(near).collect()
    }

    /// What the agent of the session must know of what a team did in its place. "" when there is nothing new.
    pub fn debrief(&self) -> String {
        let Some(job) = self.lent().filter(|job| !job.told) else {
            return String::new();
        };
        let done = job.told_steps();
        if done.is_empty() {
            return done;
        }
        let goal = self.frame.as_ref().map_or("", |frame| &frame.goal);
        let state = if self.unfinished() {
            "They stopped it before its end: only what is listed here is made, in /work."
        } else {
            "It is done, in /work."
        };
        let values = [
            ("flow", job.name.as_str()),
            ("state", state),
            ("goal", goal),
            ("done", &done),
        ];
        prompts::fill(prompts::DEBRIEF, &values)
    }

    /// It knows now.
    pub fn debriefed(&mut self) {
        let lent = self.job.iter_mut().filter(|job| job.session);
        lent.for_each(|job| job.told = true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{Ending, Heard};
    use crate::factory::graph::Node;
    use crate::factory::team::Team;
    use crate::plan::Frame;
    use crate::report::{ItemResult, ItemStatus};

    /// Tess sets the bible, then writes each chapter, that Owen reads; Owen reads the whole, and may refuse chapters.
    fn story() -> (Workflow, Vec<Agent>) {
        let mut team = Team::default();
        for (name, write) in [("Tess", true), ("Owen", false)] {
            let id = team.hire();
            let agent = team.agent_mut(&id).unwrap();
            agent.name = name.into();
            agent.may.write = write;
        }
        let step = |id: &str, who: usize, each| Node {
            each,
            ..Node::step(id, &team.agents[who].id, &format!("Does {id}"))
        };
        let graph = Graph::line(&[
            (step("bible", 0, false), ""),
            (step("write", 0, true), ""),
            (step("read", 1, true), "write"),
            (step("whole", 1, false), "write"),
        ]);
        let flow = Workflow {
            id: "w9".into(),
            name: "Long text".into(),
            part: "chapter".into(),
            settle: "the tone".into(),
            graph,
        };
        (flow, team.agents)
    }

    /// These parts, sent back for the same reason.
    fn again(parts: &[&str], why: &str) -> Vec<Redo> {
        let one = |part: &&str| Redo {
            part: (*part).into(),
            why: why.into(),
        };
        parts.iter().map(one).collect()
    }

    fn part(id: &str, after: &[&str]) -> Task {
        Task {
            id: id.into(),
            title: format!("Chapter {id}"),
            proof: format!("All of {id}."),
            after: after.iter().map(|id| (*id).into()).collect(),
            ..Task::default()
        }
    }

    /// A session whose plan has three chapters, the third after the second, with the team at work.
    fn session() -> Conversation {
        let (flow, agents) = story();
        let mut c = Conversation::new("c".into(), None, 0.0);
        c.session = Some("mine".into());
        c.begin_plan(Some("w9"), Some("a story".into()), 1.0)
            .unwrap();
        let tasks = vec![part("a", &[]), part("b", &[]), part("d", &["b"])];
        let frame = Frame {
            goal: "a story".into(),
            tasks,
            ..Frame::default()
        };
        c.propose(frame, 2.0);
        c.lend(&flow, &agents, 3.0).unwrap();
        c
    }

    fn next(c: &Conversation) -> String {
        let next = c.frame.as_ref().unwrap().next_task();
        next.map(|task| task.id.clone()).unwrap_or_default()
    }

    /// Does the next step, and says how it ended, naming these parts.
    fn step(c: &mut Conversation, status: ItemStatus, parts: &[&str]) -> String {
        let id = next(c);
        let who = c.frame.as_ref().unwrap().task(&id).unwrap().who.clone();
        c.seat(&who, 10.0);
        c.frame.as_mut().unwrap().task_mut(&id).unwrap().status = status.of_task();
        let ended = ItemResult {
            status,
            summary: format!("said of {id}"),
            shows: format!("{id}.md"),
            parts: parts.iter().map(|id| (*id).into()).collect(),
            ..ItemResult::default()
        };
        c.hand_on(&id, &ended, 12.0);
        id
    }

    fn all(c: &mut Conversation) -> Vec<String> {
        let mut done = Vec::new();
        while !next(c).is_empty() {
            done.push(step(c, ItemStatus::Done, &[]));
        }
        done
    }

    fn finish(c: &mut Conversation) {
        let judged = Ending::Judged {
            passed: true,
            evidence: String::new(),
            removed: None,
        };
        c.end_work(judged, &[], 20.0);
    }

    #[test]
    fn a_first_message_can_start_a_plan_for_a_team() {
        let mut c = Conversation::new("c".into(), None, 0.0);
        assert!(c.begin_plan(Some("w9"), None, 1.0).is_err());
        c.begin_plan(Some("w9"), Some("a story of the sea".into()), 1.0)
            .unwrap();
        assert_eq!(
            (c.title.as_str(), c.flow.as_str()),
            ("a story of the sea", "w9")
        );
        c.propose(Frame::default(), 2.0);
        c.begin_plan(None, None, 3.0).unwrap();
        assert_eq!(c.flow, "w9", "a correction keeps it");
        c.propose(Frame::default(), 4.0);
        c.drop_plan().unwrap();
        assert_eq!(c.flow, "");
    }

    #[test]
    fn each_part_is_done_to_its_end_then_the_whole_is_read() {
        let mut c = session();
        assert!(!c.is_work() && c.commits_alone() && c.begin_work(4.0));
        let first = c
            .job
            .as_ref()
            .unwrap()
            .brief("bible", &c.job.as_ref().unwrap().team[0].id);
        assert!(first.contains("make none of them here"), "{first}");
        let task = c.frame.as_ref().unwrap().task("write.b").unwrap();
        assert_eq!(task.title, "Does write: Chapter b");
        assert!(task.proof.starts_with("All of b."));
        let told = c.job.as_ref().unwrap().brief("write.b", &task.who);
        assert!(told.contains("for this one only: Chapter b"), "{told}");
        assert_eq!(
            all(&mut c),
            [
                "bible", "write.a", "read.a", "write.b", "read.b", "write.d", "read.d", "whole"
            ]
        );
        let owen = c.frame.as_ref().unwrap().task("whole").unwrap().who.clone();
        let told = c.job.as_ref().unwrap().brief("whole", &owen);
        assert!(
            told.contains("a (Chapter a), b (Chapter b), d (Chapter d)"),
            "{told}"
        );
        assert!(
            told.contains("Chapter b\": said of write.b (see write.b.md)"),
            "{told}"
        );
        assert!(!told.contains("said of read.b"), "{told}");
        assert_eq!(told.matches("<<").count(), 0);
    }

    #[test]
    fn a_refusal_of_the_whole_only_sends_back_the_parts_it_names() {
        let mut c = session();
        c.begin_work(4.0);
        while next(&c) != "whole" {
            step(&mut c, ItemStatus::Done, &[]);
        }
        step(&mut c, ItemStatus::Refused, &["b", "nope"]);
        assert_eq!(
            all(&mut c),
            ["write.b", "read.b", "whole"],
            "the third stays"
        );
        assert_eq!(c.job.as_ref().unwrap().trail.last().unwrap().step, "whole");
    }

    #[test]
    fn a_refusal_that_names_no_part_calls_the_user_who_picks() {
        let mut c = session();
        c.begin_work(4.0);
        while next(&c) != "whole" {
            step(&mut c, ItemStatus::Done, &[]);
        }
        step(&mut c, ItemStatus::Refused, &["nope"]);
        assert_eq!(next(&c), "");
        c.end_work(Ending::Blocked, &[], 13.0);
        assert!(c.redo(&again(&["nope"], ""), 14.0).is_err());
        c.redo(&again(&["d"], "it rains"), 14.0).unwrap();
        assert_eq!((c.phase, next(&c)), (Phase::Queued, "write.d".into()));
        let job = c.job.as_ref().unwrap();
        let told = job.brief("write.d", &job.team[0].id);
        assert!(
            told.contains("the user sent it back to you: it rains"),
            "{told}"
        );
    }

    #[test]
    fn refusals_are_counted_by_step() {
        let mut c = session();
        c.begin_work(4.0);
        step(&mut c, ItemStatus::Done, &[]);
        for _ in ["a", "b"] {
            step(&mut c, ItemStatus::Done, &[]);
            step(&mut c, ItemStatus::Refused, &[]);
            step(&mut c, ItemStatus::Done, &[]);
            step(&mut c, ItemStatus::Done, &[]);
        }
        assert_eq!(next(&c), "write.d", "one refusal each calls nobody");
        for _ in 0..2 {
            step(&mut c, ItemStatus::Done, &[]);
            step(&mut c, ItemStatus::Refused, &[]);
        }
        let blocked = c.frame.as_ref().unwrap().first_blocked().unwrap();
        assert!(blocked.id == "read.d" && blocked.question.contains("2 times"));
    }

    #[test]
    fn the_users_agent_comes_back_and_learns_what_was_done() {
        let mut c = session();
        c.begin_work(4.0);
        all(&mut c);
        assert_eq!(c.session, None, "each of the team has its own session");
        finish(&mut c);
        assert_eq!(c.session.as_deref(), Some("mine"));
        let told = c.debrief();
        assert!(
            told.contains("- Tess, Chapter d: said of write.d"),
            "{told}"
        );
        assert!(!told.contains("read.d") && !told.contains("<<"));
        c.debriefed();
        assert_eq!(c.debrief(), "");
        let report = c.report.as_ref().unwrap();
        assert!(!report.summary.contains("read"), "{}", report.summary);
        assert!(matches!(c.hear("and now?", 21.0), Ok(Heard::Answer { .. })));
        assert_eq!(c.session.as_deref(), Some("mine"));
    }

    #[test]
    fn the_user_sends_back_parts_of_the_result_or_agrees() {
        let mut c = session();
        c.begin_work(4.0);
        assert!(c.agree(5.0).is_err() && c.redo(&again(&["a"], ""), 5.0).is_err());
        all(&mut c);
        finish(&mut c);
        assert!(c.unread_result());
        assert!(c.redo(&again(&[""], "x"), 21.0).is_err());
        let each = [again(&["a"], "sadder"), again(&["b"], " ")].concat();
        c.redo(&each, 21.0).unwrap();
        assert_eq!(
            c.messages.last().unwrap().text,
            "Chapter a: sadder\nChapter b: do it again"
        );
        let told = |step: &str| {
            let job = c.job.as_ref().unwrap();
            job.brief(step, &job.team[0].id)
        };
        assert!(told("write.a").contains("sadder") && !told("write.b").contains("sadder"));
        assert!(c.begin_work(22.0) && c.unread_result());
        assert_eq!(
            all(&mut c),
            ["write.a", "read.a", "write.b", "read.b", "whole"]
        );
        finish(&mut c);
        c.agree(23.0).unwrap();
        assert!(!c.unread_result() && c.agree(24.0).is_err());
    }

    #[test]
    fn a_yes_to_the_last_step_is_a_yes_to_the_whole() {
        let mut c = session();
        c.begin_work(4.0);
        while next(&c) != "whole" {
            step(&mut c, ItemStatus::Done, &[]);
        }
        step(&mut c, ItemStatus::Refused, &["nope"]);
        c.end_work(Ending::Blocked, &[], 13.0);
        assert!(c.to_decide());
        c.agree(14.0).unwrap();
        assert!(c.begin_work(15.0));
        finish(&mut c);
        assert!(!c.unread_result(), "they are not asked twice");
        let off = Ending::OffTrack {
            error: String::new(),
        };
        c.phase = Phase::Working;
        c.end_work(off, &[], 16.0);
        assert!(c.to_decide(), "what went wrong is another result");
    }

    #[test]
    fn a_work_that_never_started_gives_its_plan_back() {
        let mut c = session();
        c.leave_line(5.0);
        assert_eq!((c.phase, c.flow.as_str()), (Phase::Ready, "w9"));
        assert!(c.job.is_none() && c.frame.as_ref().unwrap().tasks.len() == 3);
    }

    #[test]
    fn a_plan_in_one_piece_goes_through_the_steps_once() {
        let mut c = session();
        c.frame.as_mut().unwrap().tasks.clear();
        c.begin_work(4.0);
        assert_eq!(all(&mut c), ["bible", "write", "read", "whole"]);
        finish(&mut c);
        c.redo(&again(&[""], "shorter"), 21.0).unwrap();
        assert_eq!(all(&mut c), ["write", "read", "whole"]);
    }

    #[test]
    fn a_team_asks_one_question_at_a_time() {
        let mut c = session();
        c.begin_work(4.0);
        for task in &mut c.frame.as_mut().unwrap().tasks {
            if task.id.starts_with("write") {
                task.status = TaskStatus::Blocked;
                task.question = format!("{}?", task.id);
            }
        }
        c.end_work(Ending::Blocked, &[], 5.0);
        assert_eq!(c.report.as_ref().unwrap().question, "write.a?");
        c.hear("yes", 6.0).unwrap();
        assert_eq!(c.frame.as_ref().unwrap().count(TaskStatus::Blocked), 2);
    }

    #[test]
    fn what_blocks_a_part_lets_the_others_go_on() {
        let mut c = session();
        c.begin_work(4.0);
        step(&mut c, ItemStatus::Done, &[]);
        step(&mut c, ItemStatus::Blocked, &[]);
        let held = |c: &Conversation, id: &str| {
            let task = c.frame.as_ref().unwrap().task(id).unwrap().clone();
            c.held(&task)
        };
        assert!(!held(&c, "write.b") && held(&c, "read.a") && held(&c, "whole"));
        assert_eq!(next(&c), "write.b");
        let near: Vec<&str> = c
            .around("write.b")
            .iter()
            .map(|task| task.id.as_str())
            .collect();
        assert_eq!(near, ["bible", "write.b", "read.b", "whole"]);
    }

    #[test]
    fn what_a_reader_gets_next_is_not_read_before() {
        let mut c = session();
        c.begin_work(4.0);
        assert_eq!(c.read_by("write.a"), Some("Owen"));
        assert_eq!(
            c.read_by("bible"),
            None,
            "who comes next cannot send it back"
        );
        assert_eq!(c.read_by(""), Some("Owen"));
    }

    #[test]
    fn what_asks_for_the_plan_says_what_a_part_is() {
        let (flow, agents) = story();
        let asks = flow.asks(&agents);
        assert!(
            asks.contains("one task per chapter") && asks.contains("the tone"),
            "{asks}"
        );
        assert!(asks.contains("Tess") && !asks.contains("<<"), "{asks}");
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        assert!(
            team.flows[1]
                .asks(&team.agents)
                .contains("Leave \"tasks\" empty")
        );
    }

    #[test]
    fn a_work_kept_by_an_older_version_is_read() {
        let old = r#"{"who": "", "refused": 1, "stuck": "s2", "trail": [{"step": "s2", "back": "s1"}, {"step": "s1", "back": ""}]}"#;
        let job: Job = serde_json::from_str(old).unwrap();
        assert_eq!(job.trail[0].back, ["s1"]);
        assert!(job.trail[1].back.is_empty() && !job.session);
    }

    #[test]
    fn who_has_no_model_takes_the_one_of_the_session() {
        let mut c = session();
        c.mind.model = "mine".into();
        let who = c.job.as_ref().unwrap().team[0].id.clone();
        c.seat(&who, 5.0);
        assert_eq!(c.thinks_with().model, "mine");
        c.job.as_mut().unwrap().team[0].mind.model = "own".into();
        assert_eq!(c.thinks_with().model, "own");
    }
}
