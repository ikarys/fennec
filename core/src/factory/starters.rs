//! The workflows that are ready: who they hire, what each one does, and what they settle first.

use crate::conversation::Refused;
use crate::factory::agent::Rights;
use crate::factory::graph::{Graph, ME, Node};
use crate::factory::team::{Team, Workflow};

/// Reads only.
const READS: Rights = Rights {
    write: false,
    run: true,
    commit: false,
};
/// Changes files.
const WRITES: Rights = Rights {
    write: true,
    ..READS
};

/// An agent that is ready.
struct Member {
    name: &'static str,
    role: &'static str,
    face: &'static str,
    may: Rights,
    /// Minutes it is given.
    limit: u32,
    mission: &'static str,
    /// What shows that it is done.
    done: &'static str,
}

/// A step of a workflow that is ready.
struct Stage {
    /// Who does it, "" for the user.
    who: &'static str,
    does: &'static str,
    /// It is done once for each part.
    each: bool,
    /// The step that gets back what it refuses, from 1. 0 for none.
    back: usize,
}

/// A workflow that is ready.
pub struct Ready {
    /// Names it for whom adds it.
    pub id: &'static str,
    /// Its name in the team.
    pub name: &'static str,
    part: &'static str,
    settle: &'static str,
    stages: &'static [Stage],
}

/// What the user does in no step: a stage done once, that refuses nothing.
const fn once(who: &'static str, does: &'static str) -> Stage {
    Stage {
        who,
        does,
        each: false,
        back: 0,
    }
}

/// A stage done for each part.
const fn each(who: &'static str, does: &'static str) -> Stage {
    Stage {
        each: true,
        ..once(who, does)
    }
}

/// The same stage, that may send the work back.
const fn or_back(stage: Stage, back: usize) -> Stage {
    Stage { back, ..stage }
}

/// Everyone who can be hired ready to work.
const MEMBERS: [Member; 9] = [
    Member {
        name: "Iris",
        role: "Designer",
        face: "artist-palette",
        may: WRITES,
        limit: 60,
        mission: "Draw the screen and all its states before anyone codes it, in the style the project already has. When \
                  the request shows nothing new on a screen, say so at once: draw nothing and add no file.",
        done: "Each state that was asked for can be seen, or nothing was to be drawn.",
    },
    Member {
        name: "Hugo",
        role: "Checker",
        face: "clipboard",
        may: READS,
        limit: 30,
        mission: "Compare what is proposed with what was asked. When nothing had to be proposed, say so at once.",
        done: "Each point of the request is covered, or refused with its reason.",
    },
    Member {
        name: "Sam",
        role: "Developer",
        face: "hammer-and-wrench",
        may: WRITES,
        limit: 120,
        mission: "Write the smallest change that does what was asked, the way the project already does things.",
        done: "What was asked works, and what worked before still does.",
    },
    Member {
        name: "Vera",
        role: "Reviewer",
        face: "magnifying-glass-tilted-left",
        may: READS,
        limit: 30,
        mission: "Read the change again and look for what breaks.",
        done: "Each remark names a file and a concrete case.",
    },
    Member {
        name: "Ada",
        role: "Tests",
        face: "test-tube",
        may: WRITES,
        limit: 60,
        mission: "Write the missing tests on what just changed, edge cases included, and run them.",
        done: "The new tests pass, and fail when the change is taken out.",
    },
    Member {
        name: "Tess",
        role: "Writer",
        face: "writing-hand",
        may: WRITES,
        limit: 60,
        mission: "Write in the voice that was agreed on: scenes rather than summaries, and each character with their own way \
                  to speak. One Markdown file for each chapter, numbered in their order.",
        done: "It tells what the plan says, follows the bible, and takes up where the text before it ends.",
    },
    Member {
        name: "Owen",
        role: "Reader",
        face: "owl",
        may: READS,
        limit: 30,
        mission: "Read as a demanding reader who has the bible beside them: names, places, times, who knows what, the voice, \
                  and what was promised and never comes.",
        done: "Each remark quotes the sentence that is wrong, and what it goes against.",
    },
    Member {
        name: "Nora",
        role: "Illustrator",
        face: "artist-palette",
        may: WRITES,
        limit: 60,
        mission: "Draw with the image model. Look at each picture before you give it, and draw it again when it does not show \
                  what was asked.",
        done: "The picture is in the folder and shows what was asked, in the style that was agreed on.",
    },
    Member {
        name: "Otto",
        role: "Picture checker",
        face: "magnifying-glass-tilted-left",
        may: READS,
        limit: 30,
        mission: "Look at the picture itself, never at what is said of it. Compare the face, the hair, the clothes and the \
                  style with the reference, and count the hands and the people.",
        done: "Each difference that anyone would notice is named, with where it is in the picture.",
    },
];

/// Every workflow that is ready.
pub const READY: [Ready; 4] = [
    Ready {
        id: "feature",
        name: "Feature",
        part: "task",
        settle: "What is in, what is out, what must keep working.",
        stages: &[
            once("Iris", "Draws the screen and its states"),
            or_back(once("Hugo", "Compares the drawing with the request"), 1),
            each("Sam", "Builds what was checked"),
            or_back(each("Vera", "Reads it again and looks for what breaks"), 3),
            or_back(once("Ada", "Tests it all, edge cases included"), 3),
        ],
    },
    Ready {
        id: "quick-fix",
        name: "Quick fix",
        part: "",
        settle: "",
        stages: &[
            once("Sam", "Reproduces the bug, then fixes it"),
            or_back(once("Ada", "Keeps the bug in a test"), 1),
        ],
    },
    Ready {
        id: "long-text",
        name: "Long text",
        part: "chapter",
        settle: "Who tells the story, the tone, the length, how it ends.",
        stages: &[
            once("Tess", "Writes the bible: characters, tone, plot"),
            each(
                "Tess",
                "Writes the chapter from the bible and those before it",
            ),
            or_back(each("Owen", "Reads it against the bible"), 2),
            or_back(
                once(
                    "Owen",
                    "Reads the whole, sends back the chapter that is wrong",
                ),
                2,
            ),
        ],
    },
    Ready {
        id: "image-series",
        name: "Image series",
        part: "picture",
        settle: "The style, the format, what the character looks like, one line per scene.",
        stages: &[
            once("Nora", "Draws the reference of the character"),
            or_back(once("", "You approve the reference"), 1),
            each("Nora", "Draws the picture from the reference"),
            or_back(
                each("Otto", "Compares it with the reference and the scene"),
                3,
            ),
        ],
    },
];

impl Ready {
    /// Who it needs, each one once.
    fn members(&self) -> impl Iterator<Item = &'static Member> {
        let stages = self.stages;
        let needed = move |one: &&Member| stages.iter().any(|stage| stage.who == one.name);
        MEMBERS.iter().filter(needed)
    }

    /// How many agents it would hire.
    pub fn hires(&self, team: &Team) -> usize {
        let missing = |one: &&Member| team.like(one).is_none();
        self.members().filter(missing).count()
    }
}

impl Team {
    /// The workflows that are ready, and that this team does not have.
    pub fn ready(&self) -> impl Iterator<Item = &'static Ready> {
        let has = |one: &&Ready| self.flows.iter().any(|flow| flow.name == one.name);
        READY.iter().filter(move |one| !has(one))
    }

    /// Adds a workflow that is ready, and hires who is missing. None of them wakes up by itself. Gives its id.
    pub fn add_ready(&mut self, id: &str, now: f64) -> Result<String, Refused> {
        let mut left = self.ready();
        let ready = left.find(|one| one.id == id);
        drop(left);
        let ready = ready.ok_or(Refused("this workflow is there already, or does not exist"))?;
        for member in ready.members() {
            if self.like(member).is_none() {
                self.take_on(member, now)?;
            }
        }
        let who = |name: &str| {
            let mut members = ready.members();
            let member = members.find(|one| one.name == name);
            member.and_then(|one| self.like(one)).unwrap_or(ME)
        };
        let id = |at: usize| format!("s{at}");
        let steps = ready.stages.iter().enumerate().map(|(at, stage)| Node {
            each: stage.each,
            ..Node::step(&id(at + 1), who(stage.who), stage.does)
        });
        let backs: Vec<String> = ready.stages.iter().map(|stage| id(stage.back)).collect();
        let steps: Vec<(Node, &str)> = steps
            .zip(&backs)
            .zip(ready.stages)
            .map(|((step, back), stage)| (step, if stage.back == 0 { "" } else { back.as_str() }))
            .collect();
        let graph = Graph::line(&steps);
        let id = self.free_id("w");
        self.flows.push(Workflow {
            id: id.clone(),
            name: ready.name.into(),
            part: ready.part.into(),
            settle: ready.settle.into(),
            graph,
        });
        Ok(id)
    }

    /// Hires a team that is ready, with two workflows, when there is nothing yet.
    pub fn start_up(&mut self, now: f64) -> Result<(), Refused> {
        if !self.agents.is_empty() || !self.flows.is_empty() {
            return Err(Refused("there is a team already"));
        }
        self.add_ready("feature", now)?;
        self.add_ready("quick-fix", now)?;
        Ok(())
    }

    /// The teammate who already does what this one would.
    fn like(&self, member: &Member) -> Option<&str> {
        let same = |one: &&crate::factory::agent::Agent| {
            one.name == member.name && one.role == member.role && one.may.write == member.may.write
        };
        self.agents.iter().find(same).map(|one| one.id.as_str())
    }

    /// Hires someone who is ready.
    fn take_on(&mut self, member: &Member, now: f64) -> Result<(), Refused> {
        let id = self.hire();
        let agent = self.agent_mut(&id)?;
        agent.name = member.name.into();
        agent.role = member.role.into();
        agent.face = member.face.into();
        agent.mission = member.mission.into();
        agent.done = member.done.into();
        (agent.may, agent.limit) = (member.may, member.limit);
        agent.turn(true, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::factory::agent::{FACES, LIMITS};

    #[test]
    fn everything_that_is_ready_holds_together() {
        let mut team = Team::default();
        for ready in &READY {
            let id = team.add_ready(ready.id, 0.0).unwrap();
            let flow = team.flow(&id).unwrap();
            assert_eq!(flow.graph.steps().len(), ready.stages.len());
            assert!(flow.graph.broken().is_none(), "{}", ready.name);
            for (step, stage) in flow.graph.steps().iter().zip(ready.stages) {
                assert_eq!(step.who == ME, stage.who.is_empty(), "{}", stage.does);
                assert_eq!(
                    flow.graph.back_of(&step.id).is_some(),
                    stage.back > 0,
                    "{}",
                    stage.does
                );
            }
        }
        assert_eq!(team.agents.len(), MEMBERS.len(), "each is hired once");
        for agent in &team.agents {
            assert!(FACES.contains(&agent.face.as_str()) && LIMITS.contains(&agent.limit));
            assert!(agent.on);
        }
        assert_eq!(team.ready().count(), 0);
        assert!(team.add_ready("feature", 0.0).is_err() && team.add_ready("x", 0.0).is_err());
    }

    #[test]
    fn who_is_there_already_is_not_hired_again() {
        let mut team = Team::default();
        team.start_up(0.0).unwrap();
        assert!(team.start_up(0.0).is_err());
        let text = team.ready().find(|one| one.id == "long-text").unwrap();
        assert_eq!(text.hires(&team), 2);
        team.agents.retain(|agent| agent.name != "Ada");
        team.flows.clear();
        assert_eq!(READY[1].hires(&team), 1);
        team.add_ready("quick-fix", 0.0).unwrap();
        assert_eq!(team.agents.len(), 5);
    }
}
