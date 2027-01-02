//! The plan of a work: what the user approves before anything is built, and the tasks it is made of.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::factory::graph::ME;
use crate::handed;
use crate::reply;
use crate::text::{put_right, shorten};

/// Tasks the agent may add by itself to one plan.
pub const MAX_ADDITIONS: usize = 10;
/// Tasks of a plan, or parts of a work that a team does. What is over is left out, and the plan says so.
pub const MAX_TASKS: usize = 40;
/// What the plan says then.
const CUT: &str = "Only the first 40 are in this plan: ask for the others once these are done.";
/// Ready answers kept for one question.
const MAX_OPTIONS: usize = 4;
/// Longest name of a work.
const TITLE_WIDTH: usize = 60;

/// What the user approves: the goal, how it is proved, the limits and the tasks.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    /// Three to six words, "" when the agent gave none.
    pub title: String,
    /// What the user will have at the end.
    pub goal: String,
    /// What shows that the goal is reached, as a sentence.
    pub proof: String,
    /// Command that proves it, "" when none can.
    pub check: String,
    /// What the command said before any work.
    pub check_before: CheckBefore,
    /// What everyone who takes part must know: the tone, the style, what a character looks like. "" without it.
    pub brief: String,
    /// What the agent may not touch.
    pub limits: Vec<String>,
    /// What only the user can settle.
    pub questions: Vec<Question>,
    /// Empty for a work in one piece.
    pub tasks: Vec<Task>,
}

/// Result of the proof command before any work: one that passes already proves nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckBefore {
    /// There is no command, or it could not run.
    #[default]
    #[serde(rename = "")]
    Unknown,
    /// As it should.
    Fails,
    /// Worth a warning.
    Passes,
}

/// A question asked before the work starts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Question {
    /// What it is about, in one or two words.
    pub tag: String,
    /// The question itself.
    pub q: String,
    /// What depends on the answer.
    pub why: String,
    /// Ready answers, the recommended one first; empty when the answer is open.
    pub options: Vec<Choice>,
    /// A picture that compares them, as a path in the folder; "" without one.
    pub picture: String,
}

/// A ready answer to a question.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Written")]
pub struct Choice {
    /// The answer, in a few words.
    pub label: String,
    /// What it gives or costs, "" when it says enough.
    pub why: String,
    /// A picture of what this answer would give, as a path in the folder; "" without one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
}

/// The ways a ready answer is written: models, and older states, often give a bare text.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    /// Only the answer.
    Bare(String),
    /// With its reason.
    Full {
        /// The answer.
        label: String,
        /// The reason.
        #[serde(default)]
        why: String,
        /// Its picture.
        #[serde(default)]
        picture: String,
    },
}

impl From<Written> for Choice {
    fn from(written: Written) -> Self {
        let (label, why, picture) = match written {
            Written::Bare(label) => (label, String::new(), String::new()),
            Written::Full {
                label,
                why,
                picture,
            } => (label, why, picture_path(&picture)),
        };
        Self {
            label,
            why,
            picture,
        }
    }
}

/// One step of the plan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    /// Unique in its plan.
    pub id: String,
    /// Who does it, in a workflow; "" otherwise.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub who: String,
    /// What the user reads in the list.
    pub title: String,
    /// What it gives and how the user will see it.
    pub proof: String,
    /// Command that proves it, "" when none can.
    pub check: String,
    /// Tasks to finish first.
    pub after: Vec<String>,
    /// Where it stands.
    pub status: TaskStatus,
    /// The result in one sentence, once done.
    pub summary: String,
    /// What it needs from the user, when blocked.
    pub question: String,
    /// What proved it, or what went wrong.
    pub evidence: String,
    /// Ready answers to the question.
    pub options: Vec<Choice>,
    /// A picture that compares them, "" without one.
    pub picture: String,
}

/// Where a task stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    /// Not started.
    #[default]
    Todo,
    /// Being worked on.
    Doing,
    /// Proved.
    Done,
    /// Waits for the user.
    Blocked,
    /// Not proved after every attempt.
    Failed,
    /// The agent took it off the list.
    Dropped,
}

impl TaskStatus {
    /// Nothing is left to do on it.
    pub fn settled(self) -> bool {
        matches!(self, Self::Done | Self::Dropped)
    }
}

/// Puts `right` in the place of `wrong` in these texts. False when none has it.
fn replace(texts: [&mut String; 2], wrong: &str, right: &str) -> bool {
    let mut found = false;
    for text in texts {
        let put = put_right(text, wrong, right);
        found |= put != *text;
        *text = put;
    }
    found
}

impl Task {
    /// Puts right what the user says is wrong in its proof. False when nothing there says it.
    pub fn correct(&mut self, wrong: &str, right: &str) -> bool {
        replace([&mut self.proof, &mut self.check], wrong, right)
    }
}

impl Frame {
    /// Reads a plan written by the model, repairing what can be: ids made unique, dependencies that
    /// exist and never loop, and no list for a single task.
    pub fn read(raw: &Map<String, Value>) -> Self {
        let mut limits = reply::texts(raw, "limits");
        if reply::objects(raw, "tasks").count() > MAX_TASKS {
            limits.push(CUT.into());
        }
        Self {
            title: shorten(&reply::text(raw, "title"), TITLE_WIDTH),
            goal: reply::text(raw, "goal"),
            proof: reply::text(raw, "proof"),
            check: reply::text(raw, "check"),
            check_before: CheckBefore::Unknown,
            brief: reply::text(raw, "brief"),
            limits,
            questions: read_questions(raw),
            tasks: read_tasks(raw),
        }
    }

    /// The next task whose dependencies are settled. The user's own come last: they are called once nobody else can go on.
    pub fn next_task(&self) -> Option<&Task> {
        let open = self.tasks.iter().filter(|task| {
            task.status == TaskStatus::Todo
                && task
                    .after
                    .iter()
                    .all(|id| self.task(id).is_none_or(|dep| dep.status.settled()))
        });
        open.min_by_key(|task| task.who == ME)
    }

    /// The task with this id.
    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    /// The task with this id, to change it.
    pub fn task_mut(&mut self, id: &str) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|task| task.id == id)
    }

    /// The first task that waits for the user.
    pub fn first_blocked(&self) -> Option<&Task> {
        let mut tasks = self.tasks.iter();
        tasks.find(|task| task.status == TaskStatus::Blocked)
    }

    /// There are tasks, and none is left to do.
    pub fn all_settled(&self) -> bool {
        !self.tasks.is_empty() && self.tasks.iter().all(|task| task.status.settled())
    }

    /// How many tasks have this status.
    pub fn count(&self, status: TaskStatus) -> usize {
        self.tasks
            .iter()
            .filter(|task| task.status == status)
            .count()
    }

    /// Position of the task to show as the current one: the one in progress, else the next one.
    pub fn current(&self) -> Option<usize> {
        let at = |status| self.tasks.iter().position(|task| task.status == status);
        let next = || {
            let next = self.next_task()?;
            self.tasks.iter().position(|task| task.id == next.id)
        };
        at(TaskStatus::Doing)
            .or_else(next)
            .or_else(|| at(TaskStatus::Todo))
    }

    /// Puts back in the list what was being done when the work was cut.
    pub fn release(&mut self) {
        for task in self
            .tasks
            .iter_mut()
            .filter(|task| task.status == TaskStatus::Doing)
        {
            task.status = TaskStatus::Todo;
        }
    }

    /// Adds and drops the tasks the agent asks for, within `MAX_ADDITIONS`. Returns a line per change.
    pub fn change_list(
        &mut self,
        changes: &Map<String, Value>,
        additions: &mut usize,
    ) -> Vec<String> {
        let mut told = Vec::new();
        if self.tasks.is_empty() {
            return told;
        }
        for item in reply::objects(changes, "add") {
            if *additions >= MAX_ADDITIONS {
                break;
            }
            let id = self.free_id(format!("t{}", self.tasks.len() + 1));
            told.push(format!("added {id}: {}", reply::text(item, "why")));
            self.tasks.push(Task {
                id,
                ..read_task(item)
            });
            *additions += 1;
        }
        let known: BTreeSet<String> = self.tasks.iter().map(|task| task.id.clone()).collect();
        for task in &mut self.tasks {
            task.after.retain(|id| known.contains(id));
        }
        for item in reply::objects(changes, "drop") {
            let id = reply::text(item, "id");
            if let Some(task) = self
                .task_mut(&id)
                .filter(|task| task.status == TaskStatus::Todo)
            {
                task.status = TaskStatus::Dropped;
                told.push(format!("dropped {id}: {}", reply::text(item, "why")));
            }
        }
        told
    }

    /// Puts right what the user says is wrong in the proofs, wherever the plan repeats it. False when nothing says it.
    pub fn correct(&mut self, wrong: &str, right: &str) -> bool {
        let mut found = replace([&mut self.proof, &mut self.check], wrong, right);
        for task in &mut self.tasks {
            found |= task.correct(wrong, right);
        }
        found
    }

    /// Adds what the user asks for once every task is settled: it is proved like the whole work.
    pub fn add_fix(&mut self, text: &str) {
        let id = self.free_id(format!("fix{}", self.tasks.len() + 1));
        let (proof, check) = (self.proof.clone(), self.check.clone());
        self.tasks.push(Task {
            id,
            title: shorten(text, 90),
            proof,
            check,
            ..Task::default()
        });
    }

    /// `wanted`, made longer until no task has it.
    fn free_id(&self, mut wanted: String) -> String {
        while self.task(&wanted).is_some() {
            wanted.push('x');
        }
        wanted
    }
}

/// The questions the agent asks, leaving out the empty ones.
pub fn read_questions(raw: &Map<String, Value>) -> Vec<Question> {
    reply::objects(raw, "questions")
        .map(|item| Question {
            q: reply::text(item, "q"),
            tag: reply::text(item, "tag"),
            why: reply::text(item, "why"),
            options: read_options(item),
            picture: read_picture(item),
        })
        .filter(|question| !question.q.trim().is_empty())
        .collect()
}

/// Questions and their answers, one pair per line, as the user would say them.
pub fn said_answers(questions: &[Question], answers: &[String]) -> String {
    let lines = questions
        .iter()
        .zip(answers)
        .map(|(question, answer)| format!("{} {answer}", question.q.trim()));
    lines.collect::<Vec<_>>().join("\n")
}

/// Non-empty ready answers, the first ones only.
pub fn read_options(raw: &Map<String, Value>) -> Vec<Choice> {
    let written = raw
        .get("options")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    written
        .filter_map(|option| Choice::deserialize(option).ok())
        .filter(|option| !option.label.trim().is_empty())
        .take(MAX_OPTIONS)
        .collect()
}

/// The picture that goes with a question, as a path in the folder.
pub fn read_picture(raw: &Map<String, Value>) -> String {
    picture_path(&reply::text(raw, "picture"))
}

/// A picture the agent names, as a path in the folder. "" for anything else: it sometimes gives the name of a picture that
/// another tool keeps, and no file answers to it.
fn picture_path(written: &str) -> String {
    let path = in_folder(written);
    if handed::is_picture(&path) {
        path
    } else {
        String::new()
    }
}

/// A file the agent names, as a path in the folder.
pub fn read_path(raw: &Map<String, Value>, key: &str) -> String {
    in_folder(&reply::text(raw, key))
}

/// A path as the user's folder knows it: the agent often writes it from the root of its own. "" for one that leads out of
/// the folder: a model wrote it, and the page opens it.
pub fn in_folder(path: &str) -> String {
    let path = path.trim();
    let path = path.strip_prefix("/work/").unwrap_or(path);
    let out = path.starts_with('/') || path.split(['/', '\\']).any(|part| part == "..");
    if out { String::new() } else { path.to_owned() }
}

/// One task as the model wrote it, without its id.
fn read_task(item: &Map<String, Value>) -> Task {
    Task {
        title: reply::text(item, "title"),
        proof: reply::text(item, "proof"),
        check: reply::text(item, "check"),
        after: reply::texts(item, "after"),
        ..Task::default()
    }
}

/// The tasks of a plan, repaired.
fn read_tasks(raw: &Map<String, Value>) -> Vec<Task> {
    let mut plan = Frame::default();
    let written = reply::objects(raw, "tasks").take(MAX_TASKS);
    for (index, item) in written.enumerate() {
        let (given, by_place) = (reply::text(item, "id"), format!("t{}", index + 1));
        let id = if given.is_empty() || plan.task(&given).is_some() {
            plan.free_id(by_place)
        } else {
            given
        };
        plan.tasks.push(Task {
            id,
            ..read_task(item)
        });
    }
    let mut tasks = plan.tasks;
    if tasks.len() == 1 {
        return Vec::new();
    }
    let known: BTreeSet<String> = tasks.iter().map(|task| task.id.clone()).collect();
    for task in &mut tasks {
        let own = task.id.clone();
        task.after.retain(|id| known.contains(id) && *id != own);
    }
    if has_cycle(&tasks) {
        tasks.iter_mut().for_each(|task| task.after.clear());
    }
    tasks
}

/// Whether some tasks wait for each other: taking off the free ones, again and again, leaves some.
fn has_cycle(tasks: &[Task]) -> bool {
    let mut left: BTreeMap<&str, &[String]> = tasks
        .iter()
        .map(|task| (task.id.as_str(), task.after.as_slice()))
        .collect();
    loop {
        let free: Vec<&str> = left
            .iter()
            .filter(|(_, after)| after.iter().all(|id| !left.contains_key(id.as_str())))
            .map(|(id, _)| *id)
            .collect();
        if free.is_empty() {
            return !left.is_empty();
        }
        free.iter().for_each(|id| {
            left.remove(id);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(value: Value) -> Frame {
        Frame::read(value.as_object().unwrap())
    }

    fn two() -> Frame {
        read(json!({"goal": "g", "proof": "p", "check": "c", "tasks": [
            {"id": "t1", "title": "one", "after": ["t2"]}, {"id": "t2", "title": "two"}]}))
    }

    #[test]
    fn duplicate_ids_get_a_free_replacement() {
        for given in [
            vec!["t2", "t2"],
            vec!["t2", "t2", "t2"],
            vec!["t3", "t2", "t2"],
            vec!["t1", "t1", "t2"],
        ] {
            let tasks: Vec<_> = given.iter().map(|id| json!({"id": id})).collect();
            let frame = read(json!({ "tasks": tasks }));
            let ids: BTreeSet<_> = frame.tasks.iter().map(|task| &task.id).collect();
            assert_eq!(ids.len(), given.len(), "{given:?}");
        }
    }

    #[test]
    fn dependencies_are_repaired() {
        let frame = read(
            json!({"tasks": [{"id": "a", "after": ["a", "zz", "b"]}, {"id": "b", "after": []}]}),
        );
        assert_eq!(frame.tasks[0].after, ["b"]);
        let looped = read(
            json!({"tasks": [{"id": "a", "after": ["b"]}, {"id": "b", "after": ["a"]}, {"id": "c", "after": ["a"]}]}),
        );
        assert!(looped.tasks.iter().all(|task| task.after.is_empty()));
    }

    #[test]
    fn a_plan_that_is_too_long_is_cut_and_says_so() {
        let tasks: Vec<_> = (0..60).map(|n| json!({"id": format!("p{n}")})).collect();
        let frame = read(json!({"limits": ["the menu"], "tasks": tasks}));
        assert_eq!(frame.tasks.len(), MAX_TASKS);
        assert_eq!(frame.limits, ["the menu", CUT]);
        assert!(CUT.contains(&MAX_TASKS.to_string()));
    }

    #[test]
    fn a_path_stays_in_the_folder() {
        let path = |path: &str| read_path(json!({ "shows": path }).as_object().unwrap(), "shows");
        assert_eq!(path(" /work/a/b.png "), "a/b.png");
        for out in ["../key", "/work/a/../../key", "/etc/passwd", "a\\..\\..\\b"] {
            assert_eq!(path(out), "", "{out}");
        }
    }

    #[test]
    fn a_single_task_is_the_work_itself() {
        assert!(read(json!({"tasks": [{"id": "a"}]})).tasks.is_empty());
    }

    #[test]
    fn wrong_types_read_as_nothing() {
        let frame =
            read(json!({"goal": 1, "limits": "x", "questions": [1, {"q": "why?"}], "tasks": {}}));
        assert_eq!(
            (
                frame.goal.as_str(),
                frame.limits.len(),
                frame.questions.len()
            ),
            ("", 0, 1)
        );
    }

    #[test]
    fn tasks_come_in_the_order_of_their_dependencies() {
        let mut frame = two();
        assert_eq!(frame.next_task().unwrap().id, "t2");
        frame.task_mut("t2").unwrap().status = TaskStatus::Doing;
        assert_eq!((frame.next_task(), frame.current()), (None, Some(1)));
        frame.task_mut("t2").unwrap().status = TaskStatus::Dropped;
        assert_eq!(frame.next_task().unwrap().id, "t1");
        frame.task_mut("t1").unwrap().status = TaskStatus::Done;
        assert!(frame.all_settled() && frame.current().is_none());
    }

    #[test]
    fn the_agent_changes_its_list_within_limits() {
        let mut frame = two();
        let adds: Vec<_> = (0..12)
            .map(|n| json!({"title": n.to_string(), "why": "needed", "after": ["t1", "nope"]}))
            .collect();
        let changes =
            json!({"add": adds, "drop": [{"id": "t1", "why": "useless"}, {"id": "zz"}, 3]});
        let mut additions = 1;
        let told = frame.change_list(changes.as_object().unwrap(), &mut additions);
        assert_eq!(
            (additions, frame.tasks.len(), told.len()),
            (MAX_ADDITIONS, 11, 10)
        );
        assert_eq!(told.last().unwrap(), "dropped t1: useless");
        assert_eq!(frame.tasks[2].after, ["t1"]);
        assert!(
            Frame::default()
                .change_list(changes.as_object().unwrap(), &mut 0)
                .is_empty()
        );
    }

    #[test]
    fn a_fix_is_proved_like_the_whole_work() {
        let mut frame = two();
        frame.add_fix("in blue");
        let fix = frame.tasks.last().unwrap();
        assert_eq!(
            (fix.title.as_str(), fix.proof.as_str(), fix.check.as_str()),
            ("in blue", "p", "c")
        );
    }

    #[test]
    fn options_are_cleaned() {
        let options = |value: Value| read_options(json!({ "options": value }).as_object().unwrap());
        assert!(options(json!("the first")).is_empty());
        let found = options(json!(["one", 1, " ", null, { "label": "two", "why": "cheap" }]));
        let read: Vec<_> = found
            .iter()
            .map(|option| (option.label.as_str(), option.why.as_str()))
            .collect();
        assert_eq!(read, [("one", ""), ("two", "cheap")]);
        assert_eq!(options(json!(["1", "2", "3", "4", "5"])).len(), 4);
    }

    #[test]
    fn an_option_keeps_its_sketch() {
        let raw = json!({ "options": ["bare", { "label": "all of it", "picture": " /work/.fennec/all.png " },
            { "label": "a card of another tool", "picture": "@witch-11" }] });
        let found = read_options(raw.as_object().unwrap());
        let sketches: Vec<_> = found.iter().map(|option| option.picture.as_str()).collect();
        assert_eq!(sketches, ["", ".fennec/all.png", ""]);
        let saved = serde_json::to_value(&found).unwrap();
        assert_eq!(saved[0], json!({ "label": "bare", "why": "" }));
        assert_eq!(serde_json::from_value::<Vec<Choice>>(saved).unwrap(), found);
    }

    #[test]
    fn a_saved_plan_reads_back() {
        let saved =
            json!({"goal": "g", "check_before": "", "tasks": [{"id": "t1", "status": "doing"}]});
        let mut frame: Frame = serde_json::from_value(saved).unwrap();
        assert_eq!(frame.check_before, CheckBefore::Unknown);
        frame.release();
        assert_eq!(frame.count(TaskStatus::Todo), 1);
    }
}
