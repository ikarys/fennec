//! A work of the factory: a conversation that an agent, or a whole workflow, takes care of.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize};

use crate::conversation::{Conversation, Phase, Role};
use crate::factory::agent::Agent;
use crate::factory::graph::{Graph, ME, Node};
use crate::factory::team::Workflow;
use crate::handed;
use crate::plan::{Choice, Frame, Task, TaskStatus};
use crate::prompts;
use crate::report::{ItemResult, ItemStatus};
use crate::text::shorten;

/// Refusals of a step, one after the other, after which the user is called.
const REFUSALS: usize = 2;
/// Longest name of a work.
const TITLE_WIDTH: usize = 90;
/// The user's yes to a step.
pub(super) const APPROVE: &str = "Approve";
/// The user's no to a step, without a word.
const ANOTHER: &str = "Another version";
/// The user's yes to what was refused.
const GO_ON: &str = "Go on as it is";
/// The user's no, for the reason that was given.
const AGAIN: &str = "Send it back again";
/// What proves a workflow, besides the proof of each step.
const WHOLE_PROOF: &str = "Everything that was asked is there and works, and nothing else changed.";

/// What someone did with the work, when its turn came.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pass {
    /// The step.
    pub step: String,
    /// Who did it.
    pub who: String,
    /// It was handed on. False when it was sent back.
    pub ok: bool,
    /// What was done, or what was wrong.
    pub note: String,
    /// The steps that got it back, one per part that was refused. Empty when it was handed on.
    #[serde(deserialize_with = "one_or_more")]
    pub back: Vec<String>,
    /// The file that shows it best, as a path in the folder; "" without one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub shows: String,
    /// Seconds spent.
    pub took: f64,
}

/// What makes a conversation a work of the factory. It holds its own copy of the team: a change there disturbs nothing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Job {
    /// The agent who has it, "" when it follows a workflow.
    pub who: String,
    /// The workflow it follows, "" for none.
    pub flow: String,
    /// Name of that workflow.
    pub name: String,
    /// The steps to go through, written out for each part once the work starts.
    pub graph: Option<Graph>,
    /// The same as the user drew them, once a session started to follow them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drawn: Option<Graph>,
    /// What the steps done for each part are about: the tasks of the plan the user approved.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Task>,
    /// What one of them is called: "chapter".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
    /// The user looked at the result, and has nothing to send back.
    pub agreed: bool,
    /// The agent of the session knows what the team did.
    pub told: bool,
    /// Who takes part.
    pub team: Vec<Agent>,
    /// What each one did, the first first.
    pub trail: Vec<Pass>,
    /// It is lent to a session of the user, which is not a work of the factory.
    pub session: bool,
    /// The agent woke up by itself.
    pub woke: bool,
    /// Works before this one that left nothing to decide. This one took their place.
    pub checks: usize,
    /// The steps whose refusal waits for the user.
    #[serde(deserialize_with = "one_or_more")]
    stuck: Vec<String>,
    /// Who the engine's session belongs to now.
    seated: String,
    /// Since when, in Unix seconds.
    pub since: f64,
    /// The engine's session of everyone else.
    seats: BTreeMap<String, String>,
}

impl Job {
    /// A work for one agent.
    pub fn alone(agent: &Agent, woke: bool) -> Self {
        Self {
            who: agent.id.clone(),
            team: vec![agent.clone()],
            woke,
            ..Self::default()
        }
    }

    /// A work that goes through a workflow.
    pub fn through(flow: &Workflow, agents: &[Agent]) -> Self {
        let steps = flow.graph.steps();
        let takes_part = |agent: &&Agent| steps.iter().any(|step| step.who == agent.id);
        Self {
            flow: flow.id.clone(),
            name: flow.name.clone(),
            part: flow.part.clone(),
            team: agents.iter().filter(takes_part).cloned().collect(),
            graph: Some(flow.graph.clone()),
            ..Self::default()
        }
    }

    /// One of those who take part.
    pub fn agent(&self, id: &str) -> Option<&Agent> {
        self.team.iter().find(|agent| agent.id == id)
    }

    /// Who the engine works for now.
    pub fn seated(&self) -> Option<&Agent> {
        self.agent(&self.seated)
    }

    /// Whose turn it is: who does the current task, else who has the whole work.
    pub fn turn<'a>(&'a self, frame: Option<&'a Frame>) -> &'a str {
        let current = frame.and_then(|frame| {
            let blocked = |task: &&Task| task.status == TaskStatus::Blocked;
            let open = frame.current().and_then(|at| frame.tasks.get(at));
            frame.tasks.iter().find(blocked).or(open)
        });
        current.map_or(self.who.as_str(), |task| task.who.as_str())
    }

    /// The file that shows best what a step gave, the last time it was done.
    pub(crate) fn shown(&self, step: &str) -> Option<&str> {
        let mut passes = self.trail.iter();
        let pass = passes.rfind(|pass| pass.step == step && pass.ok)?;
        Some(pass.shows.as_str()).filter(|path| !path.is_empty())
    }

    /// Who takes part, in the order of the steps.
    fn hands(&self) -> impl DoubleEndedIterator<Item = &Agent> {
        let steps = self.graph.as_ref().map(Graph::steps).unwrap_or_default();
        let mut who: Vec<_> = steps.iter().map(|step| self.agent(&step.who)).collect();
        who.push(self.agent(&self.who));
        who.into_iter().flatten()
    }

    /// Whether somebody may change files.
    pub fn makes(&self) -> bool {
        self.hands().any(|agent| agent.may.write)
    }

    /// Who answers for the work: the last one who may change files, else the last one who takes part.
    pub fn answerer(&self) -> String {
        let maker = self.hands().rfind(|agent| agent.may.write);
        let agent = maker.or_else(|| self.hands().next_back());
        agent.map(|agent| agent.id.clone()).unwrap_or_default()
    }

    /// The plan of this work: a task per step, or a single piece for one agent.
    pub(super) fn plan(&self, goal: String) -> Frame {
        let Some(graph) = &self.graph else {
            let agent = self.team.first().cloned().unwrap_or_default();
            return Frame {
                goal,
                proof: agent.done,
                check: agent.check,
                ..Frame::default()
            };
        };
        let steps = self.in_turn(graph);
        let runs = |id: &String| steps.iter().any(|step| step.id == *id);
        let writes = |step: &Node| self.agent(&step.who).is_some_and(|agent| agent.may.write);
        // A part is proved once its last maker is done with it.
        let last_of = |part: &str| {
            let mut makers = steps.iter();
            let maker = makers.rfind(|step| step.part == part && writes(step));
            maker.map(|step| step.id.as_str())
        };
        let mut checks = Vec::new();
        let tasks = steps.iter().map(|step| {
            let agent = self.agent(&step.who);
            // Who changes nothing has nothing to prove: its word is the result.
            let check = agent.filter(|agent| agent.may.write);
            let check = check.map_or("", |agent| agent.check.as_str());
            if !check.is_empty() && !checks.contains(&check) {
                checks.push(check);
            }
            let title = if step.does.is_empty() {
                agent.map(|agent| agent.mission.clone()).unwrap_or_default()
            } else {
                step.does.clone()
            };
            let done = agent.map(|agent| agent.done.as_str()).unwrap_or_default();
            let part = self.parts.iter().find(|part| part.id == step.part);
            let proves = part.filter(|part| last_of(&part.id) == Some(step.id.as_str()));
            Task {
                id: step.id.clone(),
                who: step.who.clone(),
                title: part.map_or(title.clone(), |part| format!("{title}: {}", part.title)),
                proof: part.map_or(done.to_owned(), |part| {
                    format!("{} {done}", part.proof).trim().to_owned()
                }),
                check: both(check, proves.map_or("", |part| &part.check)),
                after: graph.prev(&step.id).into_iter().filter(runs).collect(),
                ..Task::default()
            }
        });
        let tasks = tasks.collect();
        // Each was run at its step: a later one may have broken it.
        let check = match checks.as_slice() {
            [] => String::new(),
            [one] => (*one).to_owned(),
            all => format!("({})", all.join(") && (")),
        };
        Frame {
            goal,
            proof: WHOLE_PROOF.into(),
            check,
            tasks,
            ..Frame::default()
        }
    }

    /// The steps in the order they are done, when nothing else tells: a part to its end, then the next one.
    fn in_turn<'a>(&self, graph: &'a Graph) -> Vec<&'a Node> {
        let mut steps = graph.steps();
        let place = |step: &Node| match self.parts.iter().position(|part| part.id == step.part) {
            Some(at) => at + 1,
            None => {
                let later = graph.after(&step.id);
                let mut later = later.iter().filter_map(|id| graph.node(id));
                let leads = later.any(|node| !node.part.is_empty());
                if leads { 0 } else { usize::MAX }
            }
        };
        steps.sort_by_cached_key(|step| place(step));
        steps
    }

    /// The steps that get back what this one refuses. One that looks at several parts names those it refuses: empty when
    /// it names none of them.
    pub(super) fn returns(&self, step: &str, parts: &[String]) -> Vec<String> {
        let Some(graph) = &self.graph else {
            return Vec::new();
        };
        let backs: Vec<&str> = graph.backs_of(step).collect();
        let named = |id: &&str| {
            graph
                .node(id)
                .is_some_and(|node| parts.contains(&node.part))
        };
        let whole = backs.len() < 2;
        let backs = backs.into_iter().filter(|id| whole || named(id));
        backs.map(str::to_owned).collect()
    }

    /// How many times in a row a step refused what it was given, since the user last decided about it.
    fn refusals(&self, step: &str) -> usize {
        let own = self.trail.iter().rev().filter(|pass| pass.step == step);
        own.take_while(|pass| !pass.ok && pass.who != ME).count()
    }

    /// Puts steps back to do, and everything after them. When a step is about a part, the other parts stay as they are.
    pub(super) fn undo(&mut self, frame: &mut Frame, steps: &[String]) {
        let Some(graph) = &self.graph else { return };
        let part = |id: &str| graph.node(id).map_or("", |node| node.part.as_str());
        let mut again: BTreeSet<String> = steps.iter().cloned().collect();
        for step in steps {
            let own = part(step);
            let after = graph.after(step).into_iter();
            again.extend(
                after.filter(|id| own.is_empty() || part(id).is_empty() || part(id) == own),
            );
        }
        let redone = |task: &&mut Task| again.contains(&task.id);
        for task in frame.tasks.iter_mut().filter(redone) {
            task.status = TaskStatus::Todo;
            task.options.clear();
            task.question.clear();
        }
        self.stuck.retain(|id| !again.contains(id));
    }

    /// Why a step has the work again, when it was sent back and it did nothing about it yet.
    fn fault(&self, step: &str) -> Option<&Pass> {
        let last = self
            .trail
            .iter()
            .rfind(|pass| pass.step == step || pass.back.iter().any(|back| back == step))?;
        last.back.iter().any(|back| back == step).then_some(last)
    }

    /// Name of someone, as the others know them.
    pub(crate) fn name_of(&self, who: &str) -> &str {
        if who == ME {
            "the user"
        } else {
            self.agent(who).map_or("somebody", |agent| &agent.name)
        }
    }

    /// What tells an agent who it is, what it may do, and what the others did. "" when nobody is known to do it.
    pub fn brief(&self, step: &str, who: &str) -> String {
        let Some(agent) = self.agent(who) else {
            return String::new();
        };
        let mut rights = String::new();
        if !agent.may.write {
            rights += "You only read: whatever you write in /work is dropped once you answer. What you found goes in your \
                       answer, in full, in \"summary\": nobody sees anything else of it.\n";
        }
        if !agent.may.run {
            rights += "You have no shell: never say that you ran something.\n";
        }
        if step.is_empty() {
            rights += "When there is nothing to do this time, change nothing and answer done, with that as the summary.\n";
        }
        let (mut before, mut fault, mut verdict) = (String::new(), String::new(), String::new());
        if let Some(graph) = self.graph.as_ref().filter(|_| !step.is_empty()) {
            if agent.may.write {
                rights += "Add to your answer \"shows\": the path in /work of the one file that shows best what you made, or \
                           empty.\n";
            }
            let own = graph.node(step).map_or("", |node| node.part.as_str());
            rights += &self.scope(own);
            let earlier = graph.before(step);
            let steps = self.in_turn(graph);
            for one in steps.iter().filter(|one| earlier.contains(&one.id)) {
                // Of another part, only what was made counts: not what was said of it.
                let made = self.agent(&one.who).is_some_and(|agent| agent.may.write);
                if one.part != own && !one.part.is_empty() && !made {
                    continue;
                }
                let pass = self
                    .trail
                    .iter()
                    .rfind(|pass| pass.step == one.id && pass.ok);
                if let Some(pass) = pass {
                    let name = self.name_of(&one.who);
                    let does = self
                        .title_of(&one.part)
                        .map_or_else(|| one.does.clone(), |part| format!("{}: {part}", one.does));
                    let file = match pass.shows.as_str() {
                        "" => String::new(),
                        path => format!(" (see {path})"),
                    };
                    before += &format!("- {name}, \"{does}\": {}{file}\n", pass.note);
                }
            }
            if !before.is_empty() {
                before.insert_str(0, "Done before you, in /work:\n");
            }
            if let Some(pass) = self.fault(step) {
                let name = self.name_of(&pass.who);
                fault = format!(
                    "You did your part, and {name} sent it back to you: {}\nFix that, and only that.\n",
                    pass.note
                );
            }
            if let Some(back) = graph.back_of(step).and_then(|back| graph.node(back)) {
                let name = self.name_of(&back.who);
                verdict = format!(
                    "You may refuse what you were given: answer {{\"status\": \"refused\", \"summary\": \"what is wrong, with \
                     the file and one concrete case\"}} and it goes back to {name}. Do not fix their part yourself. Refuse \
                     what breaks, or what was asked and is not there, never a matter of taste.\n"
                );
                if graph.backs_of(step).count() > 1 {
                    verdict += &self.named_parts();
                }
            }
        }
        let role = if agent.role.is_empty() {
            "agent"
        } else {
            &agent.role
        };
        prompts::fill(
            prompts::MEMBER,
            &[
                ("name", &agent.name),
                ("role", role),
                ("mission", &agent.mission),
                ("rights", &rights),
                ("before", &before),
                ("fault", &fault),
                ("verdict", &verdict),
            ],
        )
    }
}

impl Conversation {
    /// Makes it a work of the factory, in line. `said` is why it starts: the words of the user, or what woke the agent up.
    pub fn enlist(&mut self, job: Job, role: Role, said: &str, goal: String, now: f64) {
        self.title = shorten(&goal, TITLE_WIDTH);
        self.frame = Some(job.plan(goal));
        self.job = Some(job);
        self.auto_commit = self.commits_alone();
        self.say(role, said, now);
        self.enqueue(now);
    }

    /// Whether it can be committed without asking, once proved: a session, or what an agent with that right did alone.
    pub fn commits_alone(&self) -> bool {
        let job = self.job.as_ref().filter(|_| self.is_work());
        job.is_none_or(|job| job.graph.is_none() && job.team.iter().any(|agent| agent.may.commit))
    }

    /// Puts a work of the factory back in line with more to do. False for a session, which gets a plan first.
    pub fn take_more(&mut self, text: &str, now: f64) -> bool {
        if !self.is_work() {
            return false;
        }
        // Dropped with the changes: what is asked now is the whole work.
        self.frame.get_or_insert_with(|| Frame {
            goal: text.into(),
            proof: WHOLE_PROOF.into(),
            ..Frame::default()
        });
        self.notes.push(text.into());
        self.queue_again(text, now);
        true
    }

    /// An agent woke up for it, and it leaves nothing to decide.
    pub fn quiet(&self) -> bool {
        let woke = self.job.as_ref().is_some_and(|job| job.woke);
        let talked = self.messages.iter().any(|said| said.role == Role::User);
        woke && self.phase == Phase::Done && self.pending.is_empty() && !talked
    }

    /// Gives the engine's session to who works now: each has its own, and finds it again when the work comes back.
    pub fn seat(&mut self, who: &str, now: f64) {
        let Some(job) = &mut self.job else { return };
        job.since = now;
        if job.seated == who {
            return;
        }
        let left = std::mem::replace(&mut job.seated, who.into());
        if let Some(session) = self.session.take() {
            job.seats.insert(left, session);
        }
        self.session = job.seats.remove(who);
    }

    /// Seats who the user talks to about the result: in a session, its own agent.
    pub(crate) fn seat_answerer(&mut self, now: f64) {
        let work = self.job.as_ref().filter(|job| !job.session);
        let who = work.map(Job::answerer).unwrap_or_default();
        self.seat(&who, now);
    }

    /// Hands the work on, or back, once a step ended.
    pub fn hand_on(&mut self, step: &str, ended: &ItemResult, now: f64) {
        let (Some(job), Some(frame)) = (&mut self.job, &mut self.frame) else {
            return;
        };
        let who = frame.task(step).map(|task| task.who.clone());
        let ok = match ended.status {
            ItemStatus::Done => true,
            ItemStatus::Refused => false,
            ItemStatus::Blocked | ItemStatus::Failed | ItemStatus::Stopped => return,
        };
        let back = if ok {
            Vec::new()
        } else {
            job.returns(step, &ended.parts)
        };
        let note = &ended.summary;
        job.trail.push(Pass {
            step: step.into(),
            who: who.unwrap_or_default(),
            ok,
            note: note.clone(),
            back: back.clone(),
            shows: ended.shows.clone(),
            took: (now - job.since).max(0.0),
        });
        if ok {
            return;
        }
        let refused = job.refusals(step);
        if refused < REFUSALS && !back.is_empty() {
            job.undo(frame, &back);
            return;
        }
        job.stuck.push(step.into());
        let name = job.name_of(&job.seated).to_owned();
        if let Some(task) = frame.task_mut(step) {
            task.status = TaskStatus::Blocked;
            // It named nothing that can be sent back: only the user can tell what to do again.
            let (question, answers) = if back.is_empty() {
                (format!("{name} refused it. {note}"), choices(&[GO_ON]))
            } else {
                let question = format!("{name} refused it {refused} times. {note}");
                (question, choices(&[GO_ON, AGAIN]))
            };
            (task.question, task.options) = (question, answers);
        }
    }

    /// Asks the user for their yes, when their turn comes in a workflow.
    pub fn call(&mut self, step: &str) {
        let job = self.job.as_ref();
        let graph = job.and_then(|job| job.graph.as_ref());
        let before = graph.map(|graph| graph.prev(step)).unwrap_or_default();
        let mut shown = before.iter().filter_map(|id| job?.shown(id));
        let picture = shown.find(|path| handed::is_picture(path)).unwrap_or("");
        let picture = picture.to_owned();
        // One step gets it back: a word is not needed to ask it for something else.
        let returns = graph.is_some_and(|graph| graph.backs_of(step).count() == 1);
        let Some(task) = self.frame.as_mut().and_then(|frame| frame.task_mut(step)) else {
            return;
        };
        task.status = TaskStatus::Blocked;
        task.question.clone_from(&task.title);
        task.picture = picture;
        task.options = choices(if returns {
            &[APPROVE, ANOTHER]
        } else {
            &[APPROVE]
        });
    }

    /// What typing words does, when a yes or a no is waited for: "" when it is not.
    pub(crate) fn verdict_hint(&self) -> &'static str {
        match self.awaited() {
            None => "",
            Some((_, true)) => "Say what to change, and it goes back",
            Some((_, false)) => "Approve, or say something to who comes next",
        }
    }

    /// The step that waits for a yes or a no of the user, and whether a no sends it back to somebody. The others wait for
    /// their turn to ask.
    pub(crate) fn awaited(&self) -> Option<(String, bool)> {
        let (job, frame) = (self.job.as_ref()?, self.frame.as_ref()?);
        let step = frame.first_blocked()?;
        if step.who != ME && !job.stuck.contains(&step.id) {
            return None;
        }
        let back = job.graph.as_ref()?.back_of(&step.id).is_some();
        Some((step.id.clone(), back))
    }

    /// Takes the user's yes or no. False when none was waited for.
    pub(crate) fn decide(&mut self, text: &str, now: f64) -> bool {
        let Some((step, returns)) = self.awaited() else {
            return false;
        };
        let (Some(job), Some(frame)) = (&mut self.job, &mut self.frame) else {
            return false;
        };
        let text = text.trim();
        let yes = !returns || [APPROVE, GO_ON].contains(&text);
        let said = ![APPROVE, GO_ON, AGAIN].contains(&text);
        let refused = job.trail.iter().rfind(|pass| pass.step == step);
        let reason = refused.map(|pass| pass.note.clone());
        let back = match refused {
            _ if yes => Vec::new(),
            Some(pass) if !said && !pass.back.is_empty() => pass.back.clone(),
            _ => {
                let graph = job.graph.iter();
                let all = graph.flat_map(|graph| graph.backs_of(&step));
                all.map(str::to_owned).collect()
            }
        };
        job.trail.push(Pass {
            step: step.clone(),
            who: ME.into(),
            ok: yes,
            note: match reason {
                _ if yes => "Approved".into(),
                Some(reason) if !said => reason,
                _ => text.into(),
            },
            back: back.clone(),
            ..Pass::default()
        });
        job.stuck.retain(|one| *one != step);
        if yes {
            if let Some(task) = frame.task_mut(&step) {
                task.status = TaskStatus::Done;
                task.options.clear();
            }
            // Nothing comes after a step about the whole: their yes is for all of it.
            job.agreed = job.part_of(&step).is_empty() && frame.all_settled();
            if said {
                self.notes.push(text.into());
            }
        } else {
            job.undo(frame, &back);
        }
        self.enqueue(now);
        true
    }

    /// Gives what the user asks for once everything is done to who answers for the work.
    pub(crate) fn hand_fix(&mut self) {
        let Some(job) = &self.job else { return };
        let who = job.answerer();
        let last = self.frame.as_mut().and_then(|frame| frame.tasks.last_mut());
        last.into_iter().for_each(|task| task.who.clone_from(&who));
    }

    /// Leaves the place to a session of the user, and keeps its own in line.
    pub fn yield_place(&mut self) {
        self.rest();
        self.phase = Phase::Queued;
    }
}

/// Two commands that must both pass, or the one there is.
fn both(one: &str, other: &str) -> String {
    match (one, other) {
        ("", check) | (check, "") => check.into(),
        (one, other) => format!("({one}) && ({other})"),
    }
}

/// Reads one name where older states had only one, "" for none.
fn one_or_more<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Names {
        One(String),
        More(Vec<String>),
    }
    let mut names = match Names::deserialize(from)? {
        Names::One(name) => vec![name],
        Names::More(names) => names,
    };
    names.retain(|name| !name.is_empty());
    Ok(names)
}

/// Ready answers that say enough.
fn choices(labels: &[&str]) -> Vec<Choice> {
    let choice = |label: &&str| Choice {
        label: (*label).into(),
        ..Choice::default()
    };
    labels.iter().map(choice).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{Ending, Heard};
    use crate::factory::team::Team;

    /// Sam codes, Vera reviews (refuses to Sam), the user approves (refuses to Sam).
    fn work() -> Conversation {
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        team.agents[2].check = "make".into();
        let (sam, vera) = (team.agents[2].id.clone(), team.agents[3].id.clone());
        let flow = Workflow {
            id: "w".into(),
            name: "Fix".into(),
            graph: Graph::line(&[
                (Node::step("code", &sam, "Codes"), ""),
                (Node::step("read", &vera, "Reads"), "code"),
                (Node::step("yes", ME, "Is it good?"), "code"),
            ]),
            ..Workflow::default()
        };
        let mut c = Conversation::new("c".into(), None, 0.0);
        let job = Job::through(&flow, &team.agents);
        c.enlist(job, Role::User, "a bug", "a bug".into(), 1.0);
        assert!(c.begin_work(2.0));
        c
    }

    fn next(c: &Conversation) -> &str {
        let next = c.frame.as_ref().unwrap().next_task();
        next.map_or("", |task| task.id.as_str())
    }

    /// Does the next step, and says how it ended.
    fn step(c: &mut Conversation, ended: ItemStatus, note: &str) {
        let id = next(c).to_owned();
        let who = c.frame.as_ref().unwrap().task(&id).unwrap().who.clone();
        c.seat(&who, 10.0);
        c.frame.as_mut().unwrap().task_mut(&id).unwrap().status = ended.of_task();
        let ended = ItemResult {
            status: ended,
            summary: note.into(),
            ..ItemResult::default()
        };
        c.hand_on(&id, &ended, 12.0);
    }

    fn block(c: &mut Conversation) {
        c.end_work(Ending::Blocked, &[], 20.0);
    }

    #[test]
    fn each_agent_thinks_with_its_own_model() {
        let mut c = work();
        c.mind.model = "mine".into();
        let job = c.job.as_mut().unwrap();
        let (sam, vera) = (job.team[0].id.clone(), job.team[1].id.clone());
        (job.team[0].mind.effort, job.team[1].mind.effort) = ("low".into(), "xhigh".into());
        c.seat(&sam, 3.0);
        assert_eq!(c.thinks_with().effort, "low");
        c.seat(&vera, 4.0);
        assert_eq!(c.thinks_with().effort, "xhigh");
        c.job = None;
        assert_eq!(c.thinks_with().model, "mine");
    }

    #[test]
    fn a_workflow_is_a_plan_with_a_task_per_step() {
        let c = work();
        let frame = c.frame.as_ref().unwrap();
        assert_eq!(
            (frame.goal.as_str(), frame.check.as_str()),
            ("a bug", "make")
        );
        assert_eq!(frame.task("read").unwrap().after, ["code"]);
        assert_eq!(frame.task("read").unwrap().check, "");
        assert_eq!(c.job.as_ref().unwrap().team.len(), 2);
        assert!(!c.auto_commit);
    }

    #[test]
    fn what_is_refused_is_done_again_and_twice_calls_the_user() {
        let mut c = work();
        step(&mut c, ItemStatus::Done, "coded");
        assert_eq!(next(&c), "read");
        step(&mut c, ItemStatus::Refused, "it crashes on 0");
        assert_eq!(next(&c), "code");
        let job = c.job.as_ref().unwrap();
        let sam = job.turn(c.frame.as_ref()).to_owned();
        let told = job.brief("code", &sam);
        assert!(
            told.contains("Vera sent it back to you: it crashes on 0"),
            "{told}"
        );
        step(&mut c, ItemStatus::Done, "coded again");
        assert!(
            !c.job
                .as_ref()
                .unwrap()
                .brief("code", &sam)
                .contains("sent it back")
        );
        step(&mut c, ItemStatus::Refused, "still");
        assert_eq!(next(&c), "");
        block(&mut c);
        let report = c.report.as_ref().unwrap();
        assert_eq!(report.question, "Vera refused it 2 times. still");
        assert_eq!(report.options.len(), 2);
        assert_eq!(c.hear(AGAIN, 21.0), Ok(Heard::Noted));
        assert_eq!((c.phase, next(&c)), (Phase::Queued, "code"));
        let told = c.job.as_ref().unwrap().brief("code", &sam);
        assert!(
            told.contains("the user sent it back to you: still"),
            "{told}"
        );
    }

    #[test]
    fn the_user_can_let_a_refusal_pass() {
        let mut c = work();
        for _ in 0..2 {
            step(&mut c, ItemStatus::Done, "coded");
            step(&mut c, ItemStatus::Refused, "no");
        }
        block(&mut c);
        c.hear(GO_ON, 21.0).unwrap();
        assert_eq!(next(&c), "yes");
        assert!(c.notes.is_empty());
    }

    #[test]
    fn the_user_is_a_step_that_says_yes_or_what_to_change() {
        let mut c = work();
        step(&mut c, ItemStatus::Done, "coded");
        step(&mut c, ItemStatus::Done, "fine");
        c.call("yes");
        block(&mut c);
        assert_eq!(c.report.as_ref().unwrap().question, "Is it good?");
        assert!(c.verdict_hint().contains("goes back"));
        let mut no = c.clone();
        no.hear("make it blue", 21.0).unwrap();
        assert_eq!(next(&no), "code");
        assert!(no.notes.is_empty());
        assert_eq!(no.job.unwrap().trail.last().unwrap().note, "make it blue");
        c.hear(APPROVE, 21.0).unwrap();
        let frame = c.frame.as_ref().unwrap();
        assert!(c.phase == Phase::Queued && frame.all_settled() && frame.tasks.len() == 3);
        assert_eq!(c.verdict_hint(), "");
    }

    #[test]
    fn each_one_keeps_its_own_session() {
        let mut c = work();
        c.seat("a", 1.0);
        c.session = Some("of a".into());
        c.seat("b", 2.0);
        assert_eq!(c.session, None);
        c.session = Some("of b".into());
        c.seat("a", 3.0);
        assert_eq!(c.session.as_deref(), Some("of a"));
        c.seat("a", 4.0);
        assert_eq!(c.session.as_deref(), Some("of a"));
        c.seat("b", 5.0);
        assert_eq!(c.session.as_deref(), Some("of b"));
        assert_eq!(c.job.unwrap().since, 5.0);
    }

    #[test]
    fn who_only_reads_is_told_so() {
        let c = work();
        let job = c.job.as_ref().unwrap();
        let (sam, vera) = (&job.team[0], &job.team[1]);
        let told = |agent: &Agent, step| job.brief(step, &agent.id);
        assert!(told(vera, "read").contains("You only read"));
        assert!(told(vera, "read").contains("goes back to Sam"));
        assert!(!told(sam, "code").contains("only read") && !told(sam, "code").contains("refuse"));
        assert!(!told(sam, "code").contains("<<"));
        assert_eq!(job.brief("yes", ME), "");
    }

    #[test]
    fn what_the_user_adds_at_the_end_goes_to_who_can_change_files() {
        let mut c = work();
        for task in &mut c.frame.as_mut().unwrap().tasks {
            task.status = TaskStatus::Done;
        }
        c.notes.push("and blue".into());
        let judged = Ending::Judged {
            passed: true,
            evidence: String::new(),
            removed: None,
        };
        c.end_work(judged, &[], 30.0);
        let job = c.job.as_ref().unwrap();
        assert_eq!(job.turn(c.frame.as_ref()), job.team[0].id);
    }
}
