//! Who the user talks to in a session: its own agent, which does everything, or one with a mission and fewer rights.
//!
//! Who it is goes with the message of the user, never at the start of the prompt: the model server keeps what it read.

use serde::{Deserialize, Serialize};

use crate::conversation::{Conversation, Message, Phase, Refused, Role};
use crate::factory::agent::{Agent, Rights};
use crate::factory::team::Team;
use crate::mind::Mind;
use crate::past;
use crate::prompts::{self, fill};
use crate::step::{COMPACT, Gave, Step, Used};

/// The session's own agent, as the page names it.
pub const OWN: &str = "";

/// One that comes with Fennec. Agents of the team are named `a1`, `a2`…
struct Ready {
    id: &'static str,
    name: &'static str,
    role: &'static str,
    face: &'static str,
    hue: usize,
    /// What it does for the user, in the menu.
    about: &'static str,
    mission: &'static str,
}

/// Those that come with Fennec. They read, run and look, and change nothing.
const READY: [Ready; 2] = [
    Ready {
        id: "plan",
        name: "Plan",
        role: "who thinks the work through before it is built",
        face: "triangular-ruler",
        hue: 1,
        about: "thinks it through with you, builds nothing",
        mission: "think with the user about what to build, and how. Look at what exists before you speak. Say what is \
                  missing from the request, what is risky, and what you would leave out. When there are several ways, \
                  compare two or three, with what each costs, and say which one you would take. Be short: this is a \
                  discussion. Build nothing, even something small. Once the way is settled, or when the user asks for \
                  the plan, reply with only [[HANDOFF]]: never before.",
    },
    Ready {
        id: "ask",
        name: "Ask",
        role: "who answers, and proves it",
        face: "telescope",
        hue: 3,
        about: "answers and proves it, changes nothing",
        mission: "answer what the user asks, from what is really there: look before you answer, and show the line, the \
                  log or the value your answer comes from. When they ask why something happens, reproduce it when you \
                  can, say what you ruled out and how, then give the smallest fix in words, without making it. When \
                  you cannot prove an answer, say so, and say what is missing to settle it: never present a guess as \
                  a fact. Answer first, and be short.",
    },
];

/// What an agent that changes nothing is told of its rights.
const READS: &str = "You change nothing: what you write in /work is dropped once you answer, pictures in .fennec/ \
                     excepted, and no tool that acts on the world is yours. You can still run what helps you look. What \
                     you found goes in your answer. When the user asks for a change, do not make it, and never say that \
                     it is made: say in one sentence that Build does it, once they pick it beside the model.\n";
/// What one without a shell is told.
const NO_SHELL: &str = "You have no shell: never say that you ran something.\n";

/// Who gave an answer, as it was then: the agent may change, or leave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct By {
    /// Its name.
    pub name: String,
    /// Its portrait.
    pub face: String,
    /// The colour behind it.
    pub hue: usize,
}

impl By {
    /// Signs for an agent.
    pub fn of(agent: &Agent) -> Self {
        Self {
            name: agent.name.clone(),
            face: agent.face.clone(),
            hue: agent.hue,
        }
    }
}

/// The agents that come with Fennec.
pub fn ready() -> impl Iterator<Item = Agent> {
    READY.iter().map(|one| Agent {
        id: one.id.into(),
        name: one.name.into(),
        role: one.role.into(),
        face: one.face.into(),
        hue: one.hue,
        mission: one.mission.into(),
        may: Rights {
            write: false,
            run: true,
            commit: false,
        },
        ..Agent::default()
    })
}

/// What one of them does for the user, "" for an agent of the team.
pub fn about(id: &str) -> &'static str {
    let one = READY.iter().find(|one| one.id == id);
    one.map_or("", |one| one.about)
}

/// The agent of this name one can talk to, `None` for the session's own.
pub fn find(id: &str, team: &Team) -> Result<Option<Agent>, Refused> {
    if id == OWN {
        return Ok(None);
    }
    let agent = ready().find(|one| one.id == id);
    let agent = agent.map_or_else(|| team.agent(id).cloned(), Ok)?;
    if agent.mission.trim().is_empty() {
        return Err(Refused("this agent has no mission yet"));
    }
    Ok(Some(agent))
}

/// What tells an agent who it is.
fn introduction(agent: &Agent) -> String {
    let rights = [(agent.may.write, READS), (agent.may.run, NO_SHELL)];
    let rights = rights.iter().filter(|(may, _)| !may);
    let rights: String = rights.map(|(_, told)| *told).collect();
    let role = match agent.role.as_str() {
        "" => "an agent of the user",
        role => role,
    };
    fill(
        prompts::HOST,
        &[
            ("name", &agent.name),
            ("role", role),
            ("mission", &agent.mission),
            ("rights", &rights),
        ],
    )
}

/// The model no longer has what it was told before these messages, or hardly.
fn forgot(since: &[Message]) -> bool {
    let sums_up = |step: &Step| matches!(step, Step::Used(used) if used.what == COMPACT);
    let said: usize = since.iter().map(|message| message.text.len()).sum();
    // A session that starts again is only told the end of what was said.
    said > past::LONGEST / 2
        || since
            .iter()
            .any(|message| message.summed || message.steps.iter().any(sums_up))
}

impl Conversation {
    /// The user can choose who they talk to: not in a work, which has its own agents.
    pub fn picks_host(&self) -> bool {
        !self.is_work() && !self.phase.under_way()
    }

    /// The user talks to someone else from the next message on. One that has its own model brings it, and leaves with it.
    pub fn talk_to(&mut self, host: Option<Agent>) -> Result<(), Refused> {
        if !self.picks_host() {
            return Err(Refused("this work has its own agents"));
        }
        self.welcome(host);
        Ok(())
    }

    /// Changes who answers, and the model with it.
    fn welcome(&mut self, host: Option<Agent>) {
        if let Some(mind) = self.before_host.take() {
            self.mind = mind;
        }
        let own = host.as_ref().map(|agent| &agent.mind);
        if let Some(mind) = own.filter(|mind| !mind.model.is_empty()) {
            self.before_host = Some(std::mem::replace(&mut self.mind, mind.clone()));
        }
        self.host = host;
    }

    /// The session's own agent is back: what comes now is work to do.
    pub(crate) fn host_leaves(&mut self) {
        self.welcome(None);
    }

    /// The user chose the model by hand: it stays, whoever they talk to.
    pub fn keep_mind(&mut self, mind: Mind) {
        self.mind = mind;
        self.before_host = None;
    }

    /// What it thinks with when nobody else brings their model.
    pub fn own_mind(&self) -> &Mind {
        self.before_host.as_ref().unwrap_or(&self.mind)
    }

    /// Reads again who answers, as the user has it in their team now. One that left stays as it was. Gives it.
    fn meet(&mut self, team: &Team) -> Option<Agent> {
        let host = self.host.as_mut()?;
        let now = find(&host.id, team).ok().flatten();
        *host = now.unwrap_or_else(|| host.clone());
        Some(host.clone())
    }

    /// Tells the last request who answers it, when the model does not know. Gives who it is, `None` for the session's own
    /// agent.
    pub fn introduce(&mut self, team: &Team) -> Option<Agent> {
        let host = self.meet(team).filter(|_| self.picks_host());
        let aside = self.aside(host.as_ref());
        if let Some(request) = self.messages.last_mut() {
            request.aside = aside;
        }
        self.answering = Some(host.as_ref().map_or(OWN, |host| &host.id).into());
        host
    }

    /// The user picked someone else since this turn started: what they say now is not for the one that answers.
    pub fn host_waits(&self) -> bool {
        let chosen = self.host.as_ref().map_or(OWN, |host| &host.id);
        self.answering.as_deref().is_some_and(|who| who != chosen)
    }

    /// What to say of who answers, "" when the model knows.
    fn aside(&self, host: Option<&Agent>) -> String {
        let before = self.messages.split_last().map_or(&[][..], |(_, all)| all);
        let last = before.iter().rposition(|message| !message.aside.is_empty());
        let knows = last.map_or(prompts::HOST_LEFT, |at| &before[at].aside);
        let Some(host) = host else {
            return match knows {
                prompts::HOST_LEFT => String::new(),
                _ => prompts::HOST_LEFT.into(),
            };
        };
        let told = introduction(host);
        if knows == told && !last.is_some_and(|at| forgot(&before[at..])) {
            String::new()
        } else {
            told
        }
    }

    /// What tells the session's own agent that it is back, before a work it is handed. "" when it never left.
    pub fn back_to_itself(&self) -> &'static str {
        let mut told = self.messages.iter().rev();
        match told.find(|message| !message.aside.is_empty()) {
            Some(message) if message.aside != prompts::HOST_LEFT => prompts::HOST_LEFT,
            _ => "",
        }
    }

    /// Signs the last answer.
    pub fn sign(&mut self, host: Option<&Agent>) {
        if let Some(answer) = self.messages.last_mut().filter(|m| m.role == Role::Agent) {
            answer.by = host.map(By::of);
        }
    }

    /// Says under an answer that the files it changed were not kept: a model may write that they were. Pictures are, and
    /// what is out of the folder was never the user's.
    // ponytail: only what a tool for files changed is seen, not what a command wrote. Compare the copies if that is missed.
    pub fn tell_dropped(&mut self, host: Option<&Agent>, now: f64) {
        let Some(host) = host.filter(|host| !host.may.write) else {
            return;
        };
        let changed = |step: &Step| match step {
            Step::Used(Used {
                gave: Gave::Changed { path, .. },
                ..
            }) => !path.starts_with(".fennec/") && !path.starts_with('/'),
            _ => false,
        };
        let answer = self.messages.last().filter(|m| m.role == Role::Agent);
        if answer.is_some_and(|answer| answer.steps.iter().any(changed)) {
            let said = format!(
                "{} changes no file: what it edited was not kept. Pick Build to have it done.",
                host.name
            );
            self.say(Role::System, said, now);
        }
    }

    /// Someone the user picked answers about a work that went wrong, in place of sending it back to work.
    pub(crate) fn host_answers(&self) -> bool {
        self.host.is_some() && self.phase == Phase::OffTrack && !self.is_work()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::Heard;

    /// A team of one, who writes and has its own model.
    fn team() -> Team {
        let agent = Agent {
            id: "a1".into(),
            name: "Vera".into(),
            mission: "review".into(),
            may: Rights {
                write: true,
                run: true,
                commit: false,
            },
            mind: Mind {
                model: "big".into(),
                effort: "high".into(),
            },
            ..Agent::default()
        };
        let mut team = Team::default();
        team.agents.push(agent);
        team
    }

    /// Says something, has it answered, and gives what the model was told of who it is.
    fn turn(c: &mut Conversation, text: &str) -> String {
        let at = c.messages.len() as f64;
        c.hear(text, at).unwrap();
        let host = c.introduce(&team());
        let aside = c.messages.last().unwrap().aside.clone();
        c.say(Role::Agent, "ok", at + 0.5);
        c.sign(host.as_ref());
        c.rest();
        aside
    }

    fn talk(c: &mut Conversation, id: &str) {
        c.talk_to(find(id, &team()).unwrap()).unwrap();
    }

    #[test]
    fn who_answers_is_told_once_and_again_only_when_it_changes_or_is_forgotten() {
        let mut c = Conversation::default();
        assert_eq!(turn(&mut c, "hi"), "", "its own agent needs no word");
        talk(&mut c, "plan");
        let told = turn(&mut c, "a card");
        assert!(told.contains("as Plan") && told.contains("You change nothing"));
        assert!(!told.contains("<<") && !told.contains("no shell"));
        assert_eq!(turn(&mut c, "blue"), "");
        talk(&mut c, "a1");
        let told = turn(&mut c, "look");
        assert!(told.contains("as Vera, an agent of the user") && !told.contains("You change"));
        talk(&mut c, OWN);
        assert_eq!(turn(&mut c, "build it"), prompts::HOST_LEFT);
        assert_eq!(turn(&mut c, "and this"), "");

        talk(&mut c, "ask");
        assert!(turn(&mut c, "why?").contains("as Ask"));
        c.end_summary(9, 90.0);
        assert!(turn(&mut c, "and?").contains("as Ask"), "summed up");
        turn(&mut c, &"long ".repeat(past::LONGEST / 8));
        assert!(turn(&mut c, "so?").contains("as Ask"), "far away");
    }

    #[test]
    fn a_changed_mission_is_told_and_one_who_left_still_answers() {
        let (mut c, mut team) = (Conversation::default(), team());
        talk(&mut c, "a1");
        turn(&mut c, "look");
        team.agents[0].mission = "be harsh".into();
        c.hear("again", 9.0).unwrap();
        c.introduce(&team);
        assert!(c.messages.last().unwrap().aside.contains("be harsh"));
        c.rest();
        c.hear("more", 10.0).unwrap();
        let host = c.introduce(&Team::default()).unwrap();
        assert_eq!(
            (host.name.as_str(), host.mission.as_str()),
            ("Vera", "be harsh")
        );
        assert!(c.messages.last().unwrap().aside.is_empty());
    }

    #[test]
    fn going_back_takes_what_was_told_with_it() {
        let mut c = Conversation::default();
        turn(&mut c, "hi");
        talk(&mut c, "plan");
        c.hear("a card", 5.0).unwrap();
        c.messages[2].mark = Some(crate::rewind::Mark::default());
        c.introduce(&team());
        c.rest();
        c.go_back(2).unwrap();
        assert!(turn(&mut c, "a card").contains("as Plan"));
    }

    #[test]
    fn an_answer_is_signed_and_the_own_agent_signs_nothing() {
        let mut c = Conversation::default();
        turn(&mut c, "hi");
        talk(&mut c, "plan");
        turn(&mut c, "a card");
        let by = |at: usize| c.messages[at].by.as_ref().map(|by| by.name.as_str());
        assert_eq!((by(1), by(3)), (None, Some("Plan")));
    }

    #[test]
    fn files_changed_by_one_who_reads_are_said_to_be_dropped() {
        let after = |id: &str, path: &str| {
            let mut c = Conversation::default();
            talk(&mut c, id);
            turn(&mut c, "fix it");
            c.messages.last_mut().unwrap().steps = vec![Step::Used(Used {
                id: 0,
                what: "edit".into(),
                ms: 0,
                gave: Gave::Changed {
                    path: path.into(),
                    added: 1,
                    removed: 1,
                },
            })];
            let host = c.host.clone();
            c.tell_dropped(host.as_ref(), 9.0);
            c.messages.last().unwrap().text.clone()
        };
        assert!(after("ask", "cart.py").starts_with("Ask changes no file"));
        for (id, path) in [
            ("ask", ".fennec/a.png"),
            ("ask", "/tmp/try.py"),
            ("a1", "cart.py"),
            (OWN, "cart.py"),
        ] {
            assert_eq!(after(id, path), "ok", "{id} {path}");
        }
    }

    #[test]
    fn a_model_of_its_own_comes_and_leaves_with_an_agent_unless_the_user_chose() {
        let mut c = Conversation::default();
        c.mind.model = "small".into();
        talk(&mut c, "a1");
        assert_eq!(c.thinks_with().model, "big");
        talk(&mut c, "plan");
        assert_eq!(c.thinks_with().model, "small");
        talk(&mut c, "a1");
        let chosen = Mind {
            model: "other".into(),
            ..Mind::default()
        };
        c.keep_mind(chosen);
        talk(&mut c, OWN);
        assert_eq!(c.thinks_with().model, "other");
    }

    #[test]
    fn a_work_has_its_own_agents_and_an_unknown_one_is_refused() {
        let mut c = Conversation {
            phase: Phase::Working,
            ..Conversation::default()
        };
        assert!(c.talk_to(ready().next()).is_err());
        assert!(find("a9", &team()).is_err());
        let mut team = team();
        team.agents[0].mission.clear();
        assert!(find("a1", &team).is_err(), "nothing to tell it");
    }

    #[test]
    fn a_work_that_went_wrong_is_talked_about_or_goes_on() {
        let off = || Conversation {
            phase: Phase::OffTrack,
            ..Conversation::default()
        };
        let mut c = off();
        talk(&mut c, "ask");
        let heard = c.hear("why?", 1.0).unwrap();
        assert_eq!(heard, Heard::Answer { planned: false });
        assert_eq!(c.phase, Phase::OffTrack, "what it gave is still there");
        let mut c = off();
        assert_eq!(c.hear("go on", 1.0).unwrap(), Heard::Noted);
        let mut c = Conversation {
            phase: Phase::Blocked,
            ..off()
        };
        talk(&mut c, "ask");
        c.hear("blue", 1.0).unwrap();
        assert_eq!(
            (c.phase, &c.host),
            (Phase::Queued, &None),
            "it waited for this"
        );
    }

    #[test]
    fn go_gives_the_work_to_the_own_agent_which_is_told_so() {
        let mut c = Conversation::default();
        talk(&mut c, "plan");
        turn(&mut c, "a card");
        c.phase = Phase::Ready;
        c.approve(5.0).unwrap();
        assert_eq!((&c.host, c.back_to_itself()), (&None, prompts::HOST_LEFT));
        assert_eq!(Conversation::default().back_to_itself(), "");
    }
}
