//! A conversation: what was said, the work it led to, and the moves from one phase to the next.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::changes::Change;
use crate::command::{self, Piece, Words};
use crate::factory::agent::Agent;
use crate::factory::job::Job;
use crate::filed::Filed;
use crate::handed;
use crate::host::By;
use crate::memory::Offered;
use crate::mind::Mind;
use crate::plan::{Choice, Frame, Question, Task, TaskStatus};
use crate::prepared::Prepared;
use crate::ran::{End, Ran};
use crate::reading::Reading;
use crate::reply;
use crate::report::{ItemResult, ItemStatus, Outcome, Report};
use crate::rewind::{Kept, Mark};
use crate::spent::Counted;
use crate::step::{Step, Took};
use crate::text::{complaint, shorten};
use crate::waiting::Waiting;

/// Longest title taken from a first message.
pub(crate) const TITLE_WIDTH: usize = 90;

/// Where a conversation stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Just talking.
    #[default]
    Chat,
    /// The plan is being written.
    Framing,
    /// The plan needs answers.
    Questions,
    /// The plan waits for the user's go.
    Ready,
    /// Approved, in line behind another work.
    Queued,
    /// Being worked on.
    Working,
    /// Finished and proved.
    Done,
    /// Waits for the user.
    Blocked,
    /// Stopped, not proved.
    OffTrack,
}

impl Phase {
    /// The work is approved and not ended.
    pub fn under_way(self) -> bool {
        matches!(self, Self::Queued | Self::Working)
    }

    /// Changed files can be reviewed in this phase.
    pub fn reviewable(self) -> bool {
        matches!(
            self,
            Self::Chat | Self::Done | Self::Blocked | Self::OffTrack
        )
    }
}

/// Who speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The person.
    User,
    /// The model.
    Agent,
    /// Fennec itself.
    System,
}

/// One message of the log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// Who speaks.
    pub role: Role,
    /// What is said, in Markdown for the agent.
    pub text: String,
    /// What the model got in its place, when the user called a command. Empty when it got the same.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prompt: Vec<Piece>,
    /// What the model was told before these words, of who it is: the user sees it elsewhere.
    #[serde(default, rename = "_aside", skip_serializing_if = "String::is_empty")]
    pub aside: String,
    /// Who answered, `None` for the session's own agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<By>,
    /// What the agent did before it answered, or before it was stopped.
    #[serde(default)]
    pub steps: Vec<Step>,
    /// What the answer took. `None` for what is not one, and for old messages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took: Option<Took>,
    /// When, in Unix seconds.
    #[serde(default)]
    pub at: f64,
    /// What it can go back to. `None` for what is not a request or its answer, and for old messages.
    #[serde(default, rename = "_mark", skip_serializing_if = "Option::is_none")]
    pub mark: Option<Mark>,
    /// It says what went wrong, not something that was done.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
    /// The user said it while the agent worked, which read it between two steps: it is not a request of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub midway: bool,
    /// From there on, the model reads a summary of all that is above.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub summed: bool,
    /// Files went in the folder without a question, because the user chose so for this session.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unasked: bool,
    /// What the agent proposes to keep for the next sessions.
    #[serde(default, rename = "_keeps", skip_serializing_if = "Vec::is_empty")]
    pub keeps: Vec<Offered>,
    /// The files the user dropped there, for as long as it is the last thing said.
    #[serde(default, rename = "_dropped", skip_serializing_if = "Option::is_none")]
    pub dropped: Option<Kept>,
    /// The user ran it on their machine: the text is the command.
    #[serde(default, rename = "_ran", skip_serializing_if = "Option::is_none")]
    pub ran: Option<Ran>,
}

impl Message {
    /// Words alone.
    pub fn new(role: Role, text: impl Into<String>, at: f64) -> Self {
        Self {
            role,
            text: text.into(),
            prompt: Vec::new(),
            aside: String::new(),
            by: None,
            steps: Vec::new(),
            took: None,
            at,
            mark: None,
            failed: false,
            midway: false,
            summed: false,
            unasked: false,
            keeps: Vec::new(),
            dropped: None,
            ran: None,
        }
    }

    /// Words of the user.
    pub fn heard(Words { text, prompt }: Words, at: f64) -> Self {
        Self {
            prompt,
            ..Self::new(Role::User, text, at)
        }
    }

    /// What the model got.
    pub fn received(&self) -> String {
        match &self.ran {
            Some(ran) => ran.told(&self.text),
            None => command::received(&self.text, &self.prompt),
        }
    }
}

/// Tokens, as the engine counted them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Usage {
    /// Read since the start, side questions included.
    pub input: u64,
    /// Written since the start, side questions included.
    pub output: u64,
    /// Size of the last exchange.
    pub context: u64,
    /// The part of `input` whose server was heard on what it reused.
    pub told: u64,
    /// The part of `told` that was not read again: the server still had it.
    pub reused: u64,
}

/// What the agent proposes for the commit of the files that wait.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Proposal {
    /// What these files hold together, for the user.
    pub analysis: String,
    /// The whole commit message.
    pub message: String,
}

impl Proposal {
    /// What the page says while it is written.
    pub const WRITING: &str = "Writing the commit message";
}

/// Why a move is refused now. The text is for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Refused(pub &'static str);

/// It waits for nobody any more.
const STARTED: Refused = Refused("this session has already started");

/// What to do with a message the user just sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// Kept for what runs, or for the work that goes on because of it.
    Noted,
    /// To be answered. `planned`: a plan waits for approval, so nothing may be built.
    Answer {
        /// A plan waits.
        planned: bool,
    },
}

/// How a mission ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ending {
    /// The user stopped it.
    Stopped,
    /// It needs the user.
    Blocked,
    /// A task failed; `error` when it is Fennec that broke.
    OffTrack {
        /// What broke, "" otherwise.
        error: String,
    },
    /// The proof of the whole work was looked at.
    Judged {
        /// Whether it passed.
        passed: bool,
        /// What it said.
        evidence: String,
        /// What the user no longer has; `None` when it could not be told.
        removed: Option<Vec<String>>,
    },
}

/// A conversation as it is kept on disk. The fields renamed with `_` are Fennec's own memory.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Conversation {
    /// `c_` and eight hexadecimal digits.
    pub id: String,
    /// Name shown in the tree.
    pub title: String,
    /// The user gave this name: nothing else replaces it.
    #[serde(rename = "_named", skip_serializing_if = "std::ops::Not::not")]
    pub named: bool,
    /// The user's folder, when there is one.
    pub source: Option<String>,
    /// Creation, in Unix seconds.
    pub created: f64,
    /// Last change, in Unix seconds.
    pub updated: f64,
    /// When the user last had it before their eyes, in Unix seconds.
    #[serde(rename = "_seen_at")]
    pub seen_at: f64,
    /// Where it stands.
    pub phase: Phase,
    /// The engine is running for it.
    pub busy: bool,
    /// What the engine is doing now, as it says it.
    pub activity: String,
    /// It is busy with a summary the user asked for, whatever its activity says: its model may have to be loaded first.
    #[serde(rename = "_summing", skip_serializing_if = "std::ops::Not::not")]
    pub summing: bool,
    /// It was finished, its files changed, and its proof is being checked again.
    #[serde(rename = "_rechecking", skip_serializing_if = "std::ops::Not::not")]
    pub rechecking: bool,
    /// The log, oldest first.
    pub messages: Vec<Message>,
    /// The plan.
    pub frame: Option<Frame>,
    /// What the agent asked in the discussion, until the user speaks.
    pub asked: Vec<Question>,
    /// The result.
    pub report: Option<Report>,
    /// Files changed in the copy, not accepted yet.
    pub pending: Vec<Change>,
    /// Who wrote these files, as `tool:model`: a commit that names its author must not guess it.
    #[serde(rename = "_authors", skip_serializing_if = "BTreeSet::is_empty")]
    pub authors: BTreeSet<String>,
    /// Who had the files in hand since they were last looked at: they sign only what they changed.
    #[serde(skip)]
    pub at_hand: BTreeSet<String>,
    /// Tokens, absent until the engine answered once.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// What of it is in the total of its project. `None` until a turn ended.
    #[serde(rename = "_counted", skip_serializing_if = "Option::is_none")]
    pub counted: Option<Counted>,
    /// What went in the folder, the oldest first.
    #[serde(rename = "_filed", skip_serializing_if = "Vec::is_empty")]
    pub filed: Vec<Filed>,
    /// Proposed commit for the files that wait.
    pub proposal: Option<Proposal>,
    /// A proved work is accepted and committed without asking.
    pub auto_commit: bool,
    /// Its files go in its folder without asking.
    pub auto_file: bool,
    /// Commands the user allowed on their machine, for this session.
    #[serde(rename = "_allowed", skip_serializing_if = "BTreeSet::is_empty")]
    pub allowed: BTreeSet<String>,
    /// Shapes of commands the user allowed, whatever their arguments, for this session.
    #[serde(rename = "_programs", skip_serializing_if = "BTreeSet::is_empty")]
    pub programs: BTreeSet<String>,
    /// Every command runs without asking, for this session.
    #[serde(rename = "_all", skip_serializing_if = "std::ops::Not::not")]
    pub all: bool,
    /// Commands run behind the fence without asking, for this session.
    #[serde(rename = "_fenced", skip_serializing_if = "std::ops::Not::not")]
    pub fenced: bool,
    /// The model the user chose for it, and its effort. An agent of the factory has its own.
    pub mind: Mind,
    /// Who the user talks to, as it was last read in their team. `None` for its own agent.
    #[serde(rename = "_host", skip_serializing_if = "Option::is_none")]
    pub host: Option<Agent>,
    /// What it thinks with once an agent that has its own model leaves.
    #[serde(rename = "_before_host", skip_serializing_if = "Option::is_none")]
    pub before_host: Option<Mind>,
    /// Who the turn that runs was given to, by its id. A restart stops all turns.
    #[serde(skip)]
    pub answering: Option<String>,
    /// What the user will probably say next, in the agent's opinion. Until they speak.
    pub next: String,
    /// What it starts from, when another session prepared it and the user has not started it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prepared: Option<Prepared>,
    /// The workflow its plan is written for, "" for none.
    #[serde(rename = "_flow", skip_serializing_if = "String::is_empty")]
    pub flow: String,
    /// What makes it a work of the factory, or the team lent to a session.
    #[serde(rename = "_job", skip_serializing_if = "Option::is_none")]
    pub job: Option<Job>,
    /// The engine's session.
    #[serde(rename = "_session")]
    pub session: Option<String>,
    /// Only this much of the session still holds, in bytes: the user went back. The next turn starts a new one from it.
    #[serde(rename = "_session_length", skip_serializing_if = "Option::is_none")]
    pub session_length: Option<u64>,
    /// What its agent is told of the memory of the user, as it was at the first turn: what a model server read already
    /// stays word for word.
    #[serde(rename = "_remembers", skip_serializing_if = "Option::is_none")]
    pub remembers: Option<String>,
    /// The number of its next step.
    #[serde(rename = "_next_step")]
    pub next_step: u64,
    /// When files were last accepted, 0 before.
    #[serde(rename = "_accepted_at")]
    pub accepted_at: f64,
    /// What the user read of the files that wait, by their path.
    #[serde(rename = "_readings", skip_serializing_if = "BTreeMap::is_empty")]
    pub readings: BTreeMap<String, Reading>,
    /// What the user said that the agent has not read yet.
    #[serde(rename = "_notes")]
    pub notes: Vec<String>,
    /// How many of these notes the turn that runs was given. They are dropped once it answers: a model that leaves must
    /// not lose what the user said.
    #[serde(rename = "_told")]
    pub told: usize,
    /// The user does not want to wait for the next step: the one that runs is being stopped for these notes. Forgotten by
    /// a restart, which stops all.
    #[serde(skip)]
    pub rush: bool,
    /// What the user said while it answers, not read yet. Once all stops it is offered again in the line.
    #[serde(rename = "_waiting", skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<Waiting>,
    /// Since when it is in line.
    #[serde(rename = "_queued_at")]
    pub queued_at: f64,
    /// When its plan was written.
    #[serde(rename = "_planned_at")]
    pub planned_at: f64,
    /// Tasks the agent added by itself.
    #[serde(rename = "_additions")]
    pub additions: usize,
    /// Result of a work in one piece.
    #[serde(rename = "_last_item")]
    pub last_item: Option<ItemResult>,
    /// What the agent did for each task of the plan, by its id. "" for a work in one piece.
    #[serde(rename = "_did", skip_serializing_if = "BTreeMap::is_empty")]
    pub did: BTreeMap<String, Vec<Step>>,
}

impl Conversation {
    /// An empty conversation.
    pub fn new(id: String, source: Option<String>, now: f64) -> Self {
        Self {
            id,
            source,
            title: "New conversation".into(),
            created: now,
            updated: now,
            seen_at: now,
            ..Self::default()
        }
    }

    /// It answered, or ended its work, since the user last looked at it. The works of the factory have their own screen.
    pub fn unseen(&self) -> bool {
        let mut latest = self.messages.iter().rev();
        let answered = latest.find(|message| message.role == Role::Agent);
        let answered = answered.map_or(0.0, |message| message.at);
        let ended = self.report.as_ref().map_or(0.0, |report| report.ended);
        !self.is_work() && answered.max(ended) > self.seen_at
    }

    /// The factory has it. A session of the user is not a work, even when a team is lent to it.
    pub fn is_work(&self) -> bool {
        self.job.as_ref().is_some_and(|job| !job.session)
    }

    /// The model that answers now, and its effort: the ones of the agent at work, else the user's choice.
    pub fn thinks_with(&self) -> &Mind {
        let agent = self.job.as_ref().and_then(Job::seated);
        // Lent to a session, who has no model of its own takes the one the user chose there.
        let agent = agent.filter(|agent| self.is_work() || !agent.mind.model.is_empty());
        agent.map_or(&self.mind, |agent| &agent.mind)
    }

    /// The user gives it a name, which stays.
    pub fn rename(&mut self, name: &str) -> Result<(), Refused> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Refused("a session needs a name"));
        }
        self.title = shorten(name, TITLE_WIDTH);
        self.named = true;
        Ok(())
    }

    /// Names it after what it is about, unless the user gave it a name.
    pub(crate) fn entitle(&mut self, title: &str) {
        if !self.named {
            title.clone_into(&mut self.title);
        }
    }

    /// The agent names it in its first answer, better than its first words do.
    pub fn named_by_agent(&mut self, title: &str) {
        let answered = self.messages.iter().any(|said| said.role == Role::Agent);
        if !title.is_empty() && !answered && !self.is_work() {
            self.entitle(title);
        }
    }

    /// Gives it what another session prepared. It waits for the user to start it.
    pub fn prepare(&mut self, prepared: Prepared) {
        self.title.clone_from(&prepared.title);
        self.prepared = Some(prepared);
    }

    /// The user changes what it starts from.
    pub fn revise(&mut self, request: String, mut knows: Vec<String>) -> Result<(), Refused> {
        let prepared = self.prepared.as_mut().ok_or(STARTED)?;
        knows.retain(|fact| !fact.trim().is_empty());
        if request != prepared.request && !request.trim().is_empty() {
            prepared.title = shorten(&request, TITLE_WIDTH);
        }
        (prepared.request, prepared.knows) = (request, knows);
        let title = prepared.title.clone();
        self.entitle(&title);
        Ok(())
    }

    /// The user starts it. Gives its first message, to be answered.
    pub fn open(&mut self, now: f64) -> Result<String, Refused> {
        let prepared = self.prepared.take().ok_or(STARTED)?;
        if prepared.request.trim().is_empty() {
            return Err(Refused("say what you want first"));
        }
        let text = prepared.opening();
        self.hear(text.as_str(), now)?;
        self.entitle(&prepared.title);
        Ok(text)
    }

    /// Adds a message to the log.
    pub fn say(&mut self, role: Role, text: impl Into<String>, now: f64) {
        self.messages.push(Message::new(role, text, now));
    }

    /// The user asked nothing yet.
    pub fn unsaid(&self) -> bool {
        self.messages.iter().all(|said| said.role != Role::User)
    }

    /// The last thing the user said. What Fennec said since is not what an agent answers.
    pub fn answered(&mut self) -> Option<&mut Message> {
        let mut said = self.messages.iter_mut();
        said.rfind(|message| message.role == Role::User)
    }

    /// A fact the agent proposed to keep, in what it said at this time, and that still waits for the user.
    pub fn offer(&mut self, said_at: f64, text: &str) -> Result<&mut Offered, Refused> {
        let offers = self
            .messages
            .iter_mut()
            .filter(|message| message.at.total_cmp(&said_at).is_eq())
            .flat_map(|message| &mut message.keeps);
        let mut waiting = offers.filter(|offer| !offer.kept);
        waiting
            .find(|offer| offer.text == text)
            .ok_or(Refused("this is no longer proposed"))
    }

    /// The user does not want it kept.
    pub fn decline(&mut self, said_at: f64, text: &str) -> Result<(), Refused> {
        self.offer(said_at, text)?;
        for message in &mut self.messages {
            if message.at.total_cmp(&said_at).is_eq() {
                message
                    .keeps
                    .retain(|offer| offer.kept || offer.text != text);
            }
        }
        Ok(())
    }

    /// Says what went wrong, in words made to be read.
    pub fn fail(&mut self, what: &str, now: f64) {
        self.say(Role::System, complaint(what), now);
        if let Some(message) = self.messages.last_mut() {
            message.failed = true;
        }
    }

    /// The last thing said is that something went wrong: nothing came of it since.
    pub fn failed(&self) -> bool {
        self.messages.last().is_some_and(|message| message.failed)
    }

    /// Keeps what a turn did with the last thing said, which came of it.
    pub fn attach(&mut self, steps: Vec<Step>, took: Took) {
        if let Some(message) = self.messages.last_mut() {
            (message.steps, message.took) = (steps, Some(took));
        }
    }

    /// The numbers of the steps that have something to show.
    pub fn shown_steps(&self) -> HashSet<u64> {
        let answers = self.messages.iter().map(|message| &message.steps);
        let steps = answers.chain(self.did.values()).flatten();
        steps.filter_map(Step::id).collect()
    }

    /// Keeps what a turn did for a task, after what was already done for it. "" is a work in one piece.
    pub fn keep_steps(&mut self, task: &str, steps: Vec<Step>) {
        self.did.entry(task.into()).or_default().extend(steps);
    }

    /// The questions that wait for the user: the ones of the discussion, else the ones of the plan.
    pub fn questions(&self) -> &[Question] {
        match &self.frame {
            _ if self.busy => &[],
            _ if !self.asked.is_empty() => &self.asked,
            Some(frame) if self.phase == Phase::Questions => &frame.questions,
            _ => &[],
        }
    }

    /// The engine is no longer running for it.
    pub fn rest(&mut self) {
        self.busy = false;
        self.summing = false;
        if self.rechecking {
            self.leave_unproved();
        }
        self.answering = None;
        self.activity.clear();
        if let Some(ran) = self.running() {
            ran.end = End::Stopped;
        }
    }

    /// Refuses when something runs.
    pub fn at_rest(&self) -> Result<(), Refused> {
        if self.busy || self.phase.under_way() {
            Err(Refused("conversation is busy"))
        } else {
            Ok(())
        }
    }

    /// Takes a message from the user: a note for the work, or something to answer.
    pub fn hear(&mut self, words: impl Into<Words>, now: f64) -> Result<Heard, Refused> {
        let words = words.into();
        let received = words.received();
        match self.phase {
            Phase::Queued | Phase::Working => {
                self.messages.push(Message::heard(words, now));
                self.notes.push(received);
                Ok(Heard::Noted)
            }
            Phase::Blocked | Phase::OffTrack if !self.host_answers() => {
                self.host_leaves();
                self.messages.push(Message::heard(words, now));
                if !self.decide(&received, now) {
                    let told = self.told_runs() + &received;
                    self.resume(&told, now);
                }
                Ok(Heard::Noted)
            }
            phase => {
                if self.busy || phase == Phase::Framing {
                    let Words { text, prompt } = words;
                    let at = now;
                    self.waiting.push(Waiting {
                        text,
                        prompt,
                        at,
                        now: false,
                    });
                    return Ok(Heard::Noted);
                }
                let title = shorten(&handed::title(&words.text), TITLE_WIDTH);
                self.messages.push(Message::heard(words, now));
                self.asked.clear();
                self.waiting.clear();
                self.next.clear();
                self.prepared = None;
                let asked = |message: &&Message| message.role == Role::User;
                if self.messages.iter().filter(asked).count() == 1 {
                    self.entitle(&title);
                }
                self.seat_answerer(now);
                self.busy = true;
                Ok(Heard::Answer {
                    planned: matches!(phase, Phase::Questions | Phase::Ready),
                })
            }
        }
    }

    /// Sends a stopped work back in line with what the user just said.
    fn resume(&mut self, text: &str, now: f64) {
        let asked = match (&self.report, self.phase) {
            (Some(report), Phase::Blocked) => report.question.clone(),
            _ => String::new(),
        };
        self.notes.push(if asked.is_empty() {
            text.to_owned()
        } else {
            format!(
                "You asked: {asked}\nThe user says: {text}\nWhen it settles the question, use it, go on, and do not ask it \
                 again. When it asks for another session, answer with that session, blocked again on the same question."
            )
        });
        // A team asks one question at a time: the others still wait.
        let first = self.frame.as_ref().filter(|_| self.job.is_some());
        let first = first
            .and_then(Frame::first_blocked)
            .map(|task| task.id.clone());
        for task in self.frame.iter_mut().flat_map(|frame| &mut frame.tasks) {
            if first
                .as_ref()
                .is_some_and(|first| task.status == TaskStatus::Blocked && task.id != *first)
            {
                continue;
            }
            if matches!(task.status, TaskStatus::Blocked | TaskStatus::Failed) {
                task.status = TaskStatus::Todo;
                task.options.clear();
                task.picture.clear();
            }
        }
        if let Some(report) = &mut self.report {
            report.options.clear();
            report.picture.clear();
        }
        self.queue_again(text, now);
    }

    /// Back in line; a list already done gets one more task.
    pub(crate) fn queue_again(&mut self, text: &str, now: f64) {
        if let Some(frame) = self.frame.as_mut().filter(|frame| frame.all_settled()) {
            frame.add_fix(text);
            self.hand_fix();
        }
        self.enqueue(now);
    }

    /// Takes its place in line.
    pub(crate) fn enqueue(&mut self, now: f64) {
        self.phase = Phase::Queued;
        self.queued_at = now;
    }

    /// The agent starts to write the plan, with the last thing the user said, for a workflow when they chose one. A plan
    /// that is corrected keeps its own.
    pub fn begin_plan(
        &mut self,
        flow: Option<&str>,
        last: Option<Words>,
        now: f64,
    ) -> Result<(), Refused> {
        self.at_rest()?;
        if self.is_work() {
            return Err(Refused("a work of the factory already has its steps"));
        }
        if self.unsaid() && last.is_none() {
            return Err(Refused("say what you want first"));
        }
        if flow.is_some() || !matches!(self.phase, Phase::Questions | Phase::Ready) {
            self.flow = flow.unwrap_or_default().into();
        }
        if let Some(words) = last {
            if self.unsaid() {
                self.entitle(&shorten(&handed::title(&words.text), TITLE_WIDTH));
            }
            self.messages.push(Message::heard(words, now));
        }
        self.busy = true;
        self.asked.clear();
        self.next.clear();
        self.phase = Phase::Framing;
        self.activity = "Preparing the frame".into();
        Ok(())
    }

    /// The plan is ready to be read.
    pub fn propose(&mut self, frame: Frame, now: f64) {
        self.rest();
        self.planned_at = now;
        self.phase = if frame.questions.is_empty() {
            Phase::Ready
        } else {
            Phase::Questions
        };
        if !frame.title.is_empty() {
            self.entitle(&frame.title);
        }
        self.frame = Some(frame);
        // The team of the plan before is done.
        self.job = None;
        self.report = None;
        self.additions = 0;
        self.last_item = None;
        self.did.clear();
    }

    /// The proof is put right as the agent says the user asked, and the log tells it: nothing else changes what a work must
    /// hold once it is approved. False when there is nothing to put right.
    pub fn correct(&mut self, asked: &Map<String, Value>, now: f64) -> bool {
        let [wrong, right] = ["wrong", "right"].map(|key| reply::text(asked, key));
        let fair = !wrong.is_empty() && !right.is_empty();
        let frame = self.frame.as_mut().filter(|_| fair);
        if !frame.is_some_and(|frame| frame.correct(&wrong, &right)) {
            return false;
        }
        for part in self.job.iter_mut().flat_map(|job| &mut job.parts) {
            part.correct(&wrong, &right);
        }
        let said = format!("As you said, the proof now has \"{right}\" in place of \"{wrong}\".");
        self.say(Role::System, said, now);
        true
    }

    /// The user approves the plan.
    pub fn approve(&mut self, now: f64) -> Result<(), Refused> {
        if self.busy || self.phase != Phase::Ready {
            return Err(Refused("frame is not ready"));
        }
        self.waiting.clear();
        self.host_leaves();
        self.enqueue(now);
        Ok(())
    }

    /// The user drops the questions of the discussion, else the plan.
    pub fn drop_plan(&mut self) -> Result<(), Refused> {
        if self.busy || self.phase.under_way() {
            return Err(Refused("cannot cancel while running"));
        }
        if !self.asked.is_empty() {
            self.asked.clear();
            return Ok(());
        }
        self.frame = None;
        self.flow.clear();
        self.phase = Phase::Chat;
        Ok(())
    }

    /// The work starts, or goes on. False when it is not in line any more.
    pub fn begin_work(&mut self, now: f64) -> bool {
        if self.phase != Phase::Queued {
            return false;
        }
        self.spread();
        self.report = Some(Report::begin(self.report.as_ref(), now));
        self.phase = Phase::Working;
        self.busy = true;
        self.rush = false;
        self.activity = "Working".into();
        true
    }

    /// Takes a work out of the line: back to its plan when it never started, stopped otherwise.
    pub fn leave_line(&mut self, now: f64) {
        if self.phase != Phase::Queued {
            return;
        }
        let started = |report: &Report| report.started > 0.0;
        // A work of the factory has no plan to go back to.
        if self.is_work() || self.report.as_ref().is_some_and(started) {
            self.end_work(Ending::Stopped, &[], now);
        } else {
            self.take_back_team();
            self.phase = Phase::Ready;
        }
    }

    /// Ends the work. A note nobody read yet sends it back in line instead.
    pub fn end_work(&mut self, ending: Ending, summaries: &[String], now: f64) {
        self.rest();
        if matches!(ending, Ending::Judged { .. }) && !self.notes.is_empty() {
            let notes = self.notes.join(" ");
            self.queue_again(&notes, now);
            return;
        }
        if self.lent().is_some() {
            // Its own agent is the one the user talks to.
            self.seat("", now);
        }
        let frame = self.frame.clone().unwrap_or_default();
        let last = self.last_item.clone().unwrap_or_default();
        let mut report = self.report.take().unwrap_or_default();
        report.ended = now;
        report.removed = Some(Vec::new());
        report.options.clear();
        report.picture.clear();
        report.question.clear();
        report.proof_ok = false;
        if !matches!(ending, Ending::Stopped) || !summaries.is_empty() {
            report.summary = summary_of(&frame, summaries, |task| self.made(task));
        }
        (report.outcome, self.phase) = match ending {
            Ending::Stopped => {
                self.frame.iter_mut().for_each(Frame::release);
                self.say(Role::System, "Stopped.", now);
                (Outcome::Stopped, Phase::Chat)
            }
            Ending::Blocked => {
                let one = self.job.is_some();
                (report.question, report.options, report.picture) = asked_of(&frame, &last, one);
                (Outcome::Blocked, Phase::Blocked)
            }
            Ending::OffTrack { error } => {
                // Whatever they agreed on, this is another result.
                self.job.iter_mut().for_each(|job| job.agreed = false);
                if !error.is_empty() {
                    self.fail(&format!("Mission error: {error}"), now);
                }
                report.evidence = if error.is_empty() {
                    failures_of(&frame, &last)
                } else {
                    error
                };
                (Outcome::OffTrack, Phase::OffTrack)
            }
            Ending::Judged {
                passed,
                evidence,
                removed,
            } => {
                report.proof_ok = passed;
                report.evidence = evidence;
                report.removed = removed;
                if passed {
                    (Outcome::Done, Phase::Done)
                } else {
                    (Outcome::OffTrack, Phase::OffTrack)
                }
            }
        };
        self.report = Some(report);
    }

    /// Puts it back on its feet after a restart. True when something changed.
    pub fn recover(&mut self, now: f64) -> bool {
        let (was_busy, phase) = (self.busy, self.phase);
        let (summed_up, rechecked) = (self.summing, self.rechecking);
        let ran = self.runs();
        if was_busy {
            self.rest();
        }
        match phase {
            Phase::Framing => {
                self.phase = Phase::Chat;
                self.fail("Framing was interrupted by a restart.", now);
            }
            Phase::Working => {
                self.frame.iter_mut().for_each(Frame::release);
                // It keeps its place: what was asked after it does not go first.
                self.phase = Phase::Queued;
            }
            Phase::Queued => {}
            _ if summed_up => self.fail("Not summed up: interrupted by a restart.", now),
            _ if rechecked => self.fail(
                "Its proof was not checked again: interrupted by a restart.",
                now,
            ),
            // Its line in the log says it.
            _ if ran => {}
            _ if was_busy => {
                self.fail(
                    "The answer was interrupted by a restart. Say it again.",
                    now,
                );
            }
            _ => return false,
        }
        was_busy || phase != Phase::Queued
    }

    /// New list of files that wait. A proposal written for other changes no longer holds.
    pub fn set_pending(&mut self, pending: Vec<Change>) {
        let at_hand = std::mem::take(&mut self.at_hand);
        if self.pending != pending {
            self.proposal = None;
            self.authors.extend(at_hand);
        }
        self.readings
            .retain(|path, _| pending.iter().any(|change| change.path == *path));
        if pending.is_empty() {
            self.authors.clear();
        }
        self.pending = pending;
    }

    /// Files wait for the user's word. Without a folder to put them in there is nothing to decide: they stay where they are.
    pub fn undecided(&self) -> bool {
        self.source.is_some() && !self.pending.is_empty()
    }

    /// The user can say what becomes of the files that wait. What a team made is looked at first; one the user stopped
    /// gives what it has.
    pub fn decides_files(&self) -> bool {
        let looked_at = self.phase == Phase::Chat || !self.unread_result();
        self.phase.reviewable() && self.undecided() && looked_at
    }

    /// Everything was accepted: back to talking, the result staying in the log.
    pub fn accepted(&mut self, now: f64) {
        // Who takes the files has seen what the team did.
        self.job.iter_mut().for_each(|job| job.agreed = true);
        if self.phase == Phase::Chat {
            // It was said when the work was accepted.
            return;
        }
        self.phase = Phase::Chat;
        let summary = self
            .report
            .as_ref()
            .map(|report| report.summary.clone())
            .unwrap_or_default();
        if !summary.is_empty() {
            self.say(Role::Agent, summary, now);
        }
    }

    /// The changes, the plan and the result are dropped. `kept` is how to get the files back.
    pub fn discarded(&mut self, kept: Option<Kept>, now: f64) {
        self.phase = Phase::Chat;
        self.frame = None;
        self.asked.clear();
        self.next.clear();
        self.report = None;
        self.did.clear();
        self.flow.clear();
        if self.lent().is_some() {
            self.job = None;
        }
        self.say(Role::System, "Its changes are gone.", now);
        if let Some(message) = self.messages.last_mut() {
            message.dropped = kept;
        }
    }
}

/// What was done: the tasks' that `made` something, else what the attempts said.
fn summary_of(frame: &Frame, summaries: &[String], made: impl Fn(&Task) -> bool) -> String {
    let done: Vec<&str> = frame
        .tasks
        .iter()
        .filter(|task| task.status == TaskStatus::Done && made(task))
        .map(|task| task.summary.as_str())
        .collect();
    let told = if done.is_empty() {
        summaries.iter().map(String::as_str).collect()
    } else {
        done
    };
    join(told)
}

/// The questions of a blocked work, or only the first `one`. Ready answers only make sense for a single one.
fn asked_of(frame: &Frame, last: &ItemResult, one: bool) -> (String, Vec<Choice>, String) {
    let blocked: Vec<_> = frame
        .tasks
        .iter()
        .filter(|task| task.status == TaskStatus::Blocked)
        .take(if one { 1 } else { usize::MAX })
        .collect();
    match blocked.as_slice() {
        [] if last.status == ItemStatus::Blocked => (
            last.question.clone(),
            last.options.clone(),
            last.picture.clone(),
        ),
        [task] => (
            task.question.clone(),
            task.options.clone(),
            task.picture.clone(),
        ),
        tasks => (
            join(tasks.iter().map(|task| task.question.as_str()).collect()),
            Vec::new(),
            String::new(),
        ),
    }
}

/// What went wrong in a work that is off track.
fn failures_of(frame: &Frame, last: &ItemResult) -> String {
    let failed = frame
        .tasks
        .iter()
        .filter(|task| task.status == TaskStatus::Failed);
    let told = join(failed.map(|task| task.evidence.as_str()).collect());
    if told.is_empty() {
        last.evidence.clone()
    } else {
        told
    }
}

/// The non-empty texts, one per line.
fn join(texts: Vec<&str>) -> String {
    texts
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::ChangeKind;
    use crate::plan::Question;

    fn conversation(phase: Phase) -> Conversation {
        Conversation {
            phase,
            ..Conversation::new("c_00000001".into(), None, 1.0)
        }
    }

    fn task(id: &str, status: TaskStatus) -> Task {
        Task {
            id: id.into(),
            status,
            summary: format!("did {id}"),
            question: format!("{id}?"),
            evidence: format!("{id}!"),
            options: vec![Choice::default()],
            ..Task::default()
        }
    }

    #[test]
    fn what_is_proposed_is_kept_or_declined_once() {
        let mut c = conversation(Phase::Chat);
        c.say(Role::Agent, "Noted", 2.0);
        let offer = |text: &str| Offered {
            text: text.into(),
            ..Offered::default()
        };
        c.messages[0].keeps = vec![offer("one"), offer("two")];
        assert!(c.offer(1.0, "one").is_err() && c.offer(2.0, "three").is_err());
        c.offer(2.0, "one").unwrap().kept = true;
        assert!(c.offer(2.0, "one").is_err() && c.decline(2.0, "one").is_err());
        c.decline(2.0, "two").unwrap();
        assert_eq!(c.messages[0].keeps.len(), 1);
    }

    #[test]
    fn a_prepared_session_is_changed_then_started_once() {
        let mut c = conversation(Phase::Chat);
        assert!(c.revise("x".into(), Vec::new()).is_err() && c.open(1.0).is_err());
        c.prepare(Prepared {
            title: "A card".into(),
            from_title: "The shop".into(),
            ..Prepared::default()
        });
        assert!(c.clone().open(1.0).is_err(), "nothing to ask");
        c.revise("Add a card".into(), vec!["Euros".into(), " ".into()])
            .unwrap();
        assert_eq!(c.title, "Add a card", "the name follows the request");
        c.revise(" ".into(), Vec::new()).unwrap();
        assert_eq!(c.title, "Add a card");
        c.revise("Add a card".into(), vec!["Euros".into()]).unwrap();
        let text = c.open(2.0).unwrap();
        assert_eq!(
            text,
            "Add a card\n\nFrom the session \"The shop\":\n- Euros"
        );
        assert_eq!((c.title.as_str(), c.messages.len()), ("Add a card", 1));
        assert!(c.busy && c.prepared.is_none() && c.open(3.0).is_err());
    }

    fn working(tasks: Vec<Task>) -> Conversation {
        let mut c = conversation(Phase::Queued);
        c.frame = Some(Frame {
            goal: "g".into(),
            proof: "p".into(),
            tasks,
            ..Frame::default()
        });
        assert!(c.begin_work(2.0));
        c
    }

    fn judged(passed: bool) -> Ending {
        Ending::Judged {
            passed,
            evidence: "seen".into(),
            removed: Some(vec!["x".into()]),
        }
    }

    #[test]
    fn the_first_message_names_the_conversation() {
        let mut c = conversation(Phase::Chat);
        assert_eq!(
            c.hear("  do\nit ", 2.0),
            Ok(Heard::Answer { planned: false })
        );
        assert_eq!((c.title.as_str(), c.busy), ("do it", true));
        assert_eq!(c.hear("again", 3.0), Ok(Heard::Noted));
        assert_eq!((c.messages.len(), c.waiting.len()), (1, 1));
        c.rest();
        c.hear("more", 3.0).unwrap();
        assert_eq!(c.title, "do it");
    }

    #[test]
    fn questions_wait_until_the_user_speaks() {
        let question = |q: &str| Question {
            q: q.into(),
            ..Question::default()
        };
        let mut c = conversation(Phase::Questions);
        c.frame = Some(Frame {
            questions: vec![question("Which plan?")],
            ..Frame::default()
        });
        assert_eq!(c.questions(), [question("Which plan?")]);
        c.phase = Phase::Chat;
        assert!(c.questions().is_empty());
        c.asked = vec![question("Which look?")];
        assert_eq!(c.questions(), [question("Which look?")]);
        let mut dropped = c.clone();
        dropped.drop_plan().unwrap();
        assert!(dropped.questions().is_empty() && dropped.frame.is_some());
        c.hear("Dark", 2.0).unwrap();
        c.rest();
        assert!(c.questions().is_empty());
    }

    #[test]
    fn nothing_is_built_while_a_plan_waits() {
        for phase in [Phase::Questions, Phase::Ready] {
            assert_eq!(
                conversation(phase).hear("x", 1.0),
                Ok(Heard::Answer { planned: true })
            );
        }
        let mut framing = conversation(Phase::Framing);
        assert_eq!(framing.hear("x", 1.0), Ok(Heard::Noted));
        assert_eq!(framing.waiting.len(), 1);
    }

    #[test]
    fn a_name_the_user_gave_stays() {
        let mut c = conversation(Phase::Chat);
        assert!(c.rename("  ").is_err());
        c.rename("  The shop ").unwrap();
        c.hear("Paint the door", 1.0).unwrap();
        assert_eq!(c.title, "The shop", "not named after the first message");
        let frame = Frame {
            title: "Doors".into(),
            ..Frame::default()
        };
        c.propose(frame, 2.0);
        assert_eq!(c.title, "The shop", "nor after the plan");
        c.rename("Doors and windows").unwrap();
        assert_eq!(c.title, "Doors and windows");
    }

    #[test]
    fn a_plan_names_the_work_and_asks_first() {
        let mut c = conversation(Phase::Chat);
        assert!(
            c.begin_plan(None, None, 1.0).is_err(),
            "nothing was said yet"
        );
        c.say(Role::User, "a request", 1.0);
        c.begin_plan(None, None, 1.0).unwrap();
        assert!(c.begin_plan(None, None, 1.0).is_err());
        c.propose(
            Frame {
                title: "Short name".into(),
                questions: vec![Question::default()],
                ..Frame::default()
            },
            1.0,
        );
        assert_eq!(
            (c.title.as_str(), c.phase, c.busy),
            ("Short name", Phase::Questions, false)
        );
        assert!(c.approve(1.0).is_err());
        c.propose(Frame::default(), 1.0);
        assert_eq!((c.title.as_str(), c.phase), ("Short name", Phase::Ready));
        c.approve(4.0).unwrap();
        assert_eq!((c.phase, c.queued_at), (Phase::Queued, 4.0));
        assert!(c.drop_plan().is_err());
    }

    #[test]
    fn an_answer_sends_a_blocked_work_back_in_line() {
        let mut c = working(vec![
            task("t1", TaskStatus::Done),
            task("t2", TaskStatus::Blocked),
        ]);
        c.end_work(Ending::Blocked, &[], 3.0);
        let report = c.report.clone().unwrap();
        assert_eq!(
            (
                report.question.as_str(),
                report.options.len(),
                report.outcome
            ),
            ("t2?", 1, Outcome::Blocked)
        );
        assert_eq!(c.hear("the first", 4.0), Ok(Heard::Noted));
        assert_eq!(
            (c.phase, c.frame.as_ref().unwrap().tasks[1].status),
            (Phase::Queued, TaskStatus::Todo)
        );
        assert!(c.notes[0].contains("t2?") && c.notes[0].contains("the first"));
        assert!(c.report.as_ref().unwrap().options.is_empty());
    }

    #[test]
    fn several_questions_have_no_ready_answer() {
        let mut c = working(vec![
            task("t1", TaskStatus::Blocked),
            task("t2", TaskStatus::Blocked),
        ]);
        c.end_work(Ending::Blocked, &[], 3.0);
        let report = c.report.unwrap();
        assert_eq!(
            (report.question.as_str(), report.options.len()),
            ("t1?\nt2?", 0)
        );
    }

    #[test]
    fn a_work_in_one_piece_asks_too() {
        let mut c = working(vec![]);
        c.last_item = Some(ItemResult {
            status: ItemStatus::Blocked,
            question: "which?".into(),
            options: vec![Choice::default()],
            ..ItemResult::default()
        });
        c.end_work(Ending::Blocked, &[], 3.0);
        let report = c.report.unwrap();
        assert_eq!(
            (report.question.as_str(), report.options.len()),
            ("which?", 1)
        );
    }

    #[test]
    fn a_late_note_adds_a_task_and_goes_on() {
        let mut c = working(vec![
            task("t1", TaskStatus::Done),
            task("t2", TaskStatus::Dropped),
        ]);
        c.hear("in blue", 3.0).unwrap();
        c.end_work(judged(true), &[], 4.0);
        assert_eq!(c.phase, Phase::Queued);
        assert_eq!(c.frame.as_ref().unwrap().tasks[2].title, "in blue");
        let mut stopped = working(vec![
            task("t1", TaskStatus::Doing),
            task("t2", TaskStatus::Todo),
        ]);
        stopped.hear("in blue", 3.0).unwrap();
        stopped.end_work(Ending::Stopped, &[], 4.0);
        assert_eq!(
            (stopped.phase, stopped.report.unwrap().outcome),
            (Phase::Chat, Outcome::Stopped)
        );
        assert_eq!(stopped.frame.unwrap().tasks[0].status, TaskStatus::Todo);
    }

    #[test]
    fn the_proof_decides_the_outcome() {
        let mut c = working(vec![
            task("t1", TaskStatus::Done),
            task("t2", TaskStatus::Done),
        ]);
        c.end_work(judged(true), &["ignored".into()], 4.0);
        let report = c.report.unwrap();
        assert_eq!(
            (c.phase, report.proof_ok, report.summary.as_str()),
            (Phase::Done, true, "did t1\ndid t2")
        );
        assert_eq!(report.removed, Some(vec!["x".into()]));
        let mut bad = working(vec![]);
        bad.end_work(judged(false), &["tried".into()], 4.0);
        assert_eq!(
            (bad.phase, bad.report.unwrap().summary.as_str()),
            (Phase::OffTrack, "tried")
        );
    }

    #[test]
    fn off_track_says_what_went_wrong() {
        let evidence = |c: Conversation| c.report.unwrap().evidence;
        let mut failed = working(vec![
            task("t1", TaskStatus::Failed),
            task("t2", TaskStatus::Todo),
        ]);
        failed.end_work(
            Ending::OffTrack {
                error: String::new(),
            },
            &[],
            4.0,
        );
        assert_eq!(evidence(failed), "t1!");
        let mut single = working(vec![]);
        single.last_item = Some(ItemResult::failed(" no \n"));
        single.end_work(
            Ending::OffTrack {
                error: String::new(),
            },
            &[],
            4.0,
        );
        assert_eq!(evidence(single), "no");
        let mut broken = working(vec![]);
        broken.end_work(
            Ending::OffTrack {
                error: "disk".into(),
            },
            &[],
            4.0,
        );
        assert_eq!(broken.messages.last().unwrap().text, "Mission error: disk");
        assert_eq!(evidence(broken), "disk");
    }

    #[test]
    fn leaving_the_line_depends_on_whether_it_started() {
        let mut fresh = conversation(Phase::Queued);
        fresh.leave_line(2.0);
        assert_eq!(
            (fresh.phase, fresh.report.is_none(), fresh.messages.len()),
            (Phase::Ready, true, 0)
        );
        let mut started = working(vec![
            task("t1", TaskStatus::Done),
            task("t2", TaskStatus::Todo),
        ]);
        started.enqueue(3.0);
        started.leave_line(4.0);
        let report = started.report.unwrap();
        assert_eq!(
            (started.phase, report.outcome, report.ended),
            (Phase::Chat, Outcome::Stopped, 4.0)
        );
        assert_eq!(started.messages.last().unwrap().text, "Stopped.");
    }

    #[test]
    fn a_restart_leaves_nothing_hanging() {
        let mut chat = Conversation {
            busy: true,
            ..conversation(Phase::Chat)
        };
        assert!(chat.recover(2.0) && !chat.busy && chat.messages.len() == 1);
        let mut framing = Conversation {
            busy: true,
            ..conversation(Phase::Framing)
        };
        assert!(
            framing.recover(2.0) && framing.phase == Phase::Chat && framing.messages.len() == 1
        );
        let mut work = working(vec![
            task("t1", TaskStatus::Doing),
            task("t2", TaskStatus::Todo),
        ]);
        work.queued_at = 1.0;
        assert!(work.recover(2.0) && work.phase == Phase::Queued && work.messages.is_empty());
        // It was there first: it does not go behind those that came after it.
        assert_eq!(work.queued_at, 1.0);
        assert_eq!(work.frame.unwrap().tasks[0].status, TaskStatus::Todo);
        assert!(
            !conversation(Phase::Done).recover(2.0) && !conversation(Phase::Queued).recover(2.0)
        );
    }

    #[test]
    fn a_proposal_holds_for_its_own_changes_only() {
        let change = |path: &str| Change::new(path, ChangeKind::Added);
        let mut c = conversation(Phase::Done);
        c.set_pending(vec![change("a")]);
        c.proposal = Some(Proposal::default());
        c.set_pending(vec![change("a")]);
        assert!(c.proposal.is_some());
        c.at_hand.insert("Fennec:talker".into());
        c.set_pending(vec![change("a")]);
        assert!(c.authors.is_empty(), "who only talked wrote nothing");
        c.at_hand.insert("Fennec:glimmer".into());
        c.set_pending(vec![change("b")]);
        assert!(c.proposal.is_none() && c.authors.contains("Fennec:glimmer"));
        assert_eq!(c.authors.len(), 1);
        c.set_pending(Vec::new());
        assert!(c.authors.is_empty(), "the next changes have their own");
    }

    #[test]
    fn a_conversation_of_the_first_version_reads_back() {
        let saved = r#"{"id": "c_00000001", "title": "t", "source": null, "created": 1.5, "updated": 2, "phase": "off_track",
            "busy": false, "activity": "", "messages": [{"role": "user", "text": "hi", "steps": [], "at": 1.5}],
            "frame": null, "report": {"outcome": "off_track"}, "pending": [{"path": "a", "kind": "added"}],
            "_session": null, "_notes": [], "_last_item": {"status": "failed", "list_changes": {}, "choices": []}}"#;
        let c: Conversation = serde_json::from_str(saved).unwrap();
        assert_eq!(
            (c.phase, c.pending.len(), c.messages[0].role),
            (Phase::OffTrack, 1, Role::User)
        );
        assert!(serde_json::to_value(&c).unwrap().get("_notes").is_some());
    }
}
