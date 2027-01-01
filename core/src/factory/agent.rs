//! A teammate of the factory: what it is for, what wakes it up, what it may do.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::conversation::Refused;
use crate::mind::{Known, Mind, MindChange};

/// Failures in a row, when it woke up by itself, after which it rests.
const FAILURES: u32 = 2;
/// Why one that cannot tell when it is done does not work.
pub const NOT_READY: &str = "It needs a mission, and a way to know it is done.";
/// The portraits there are, by the name of their drawing.
pub const FACES: [&str; 18] = [
    "robot",
    "telescope",
    "writing-hand",
    "rocket",
    "test-tube",
    "broom",
    "shield",
    "hammer-and-wrench",
    "books",
    "bar-chart",
    "artist-palette",
    "speech-balloon",
    "fox",
    "owl",
    "beaver",
    "magnifying-glass-tilted-left",
    "triangular-ruler",
    "clipboard",
];
/// How many colours portraits have.
pub const HUES: usize = 6;
/// The times an agent can be given, in minutes.
pub const LIMITS: [u32; 4] = [30, 60, 120, 240];

/// What wakes an agent up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wake {
    /// Only the work it is given.
    #[default]
    Work,
    /// New commits in one of its projects.
    Commit,
    /// Every 15 minutes.
    Quarter,
    /// Every night at 02:00.
    Night,
    /// Every Monday at 08:00.
    Monday,
}

impl Wake {
    /// Every one, in the order they are offered.
    pub const ALL: [Self; 5] = [
        Self::Work,
        Self::Commit,
        Self::Quarter,
        Self::Night,
        Self::Monday,
    ];

    /// In words.
    pub fn label(self) -> &'static str {
        match self {
            Self::Work => "When you give it work",
            Self::Commit => "At each commit",
            Self::Quarter => "Every 15 minutes",
            Self::Night => "Every night at 02:00",
            Self::Monday => "Every Monday at 08:00",
        }
    }
}

/// What an agent may do. Everything it writes stays in a private copy until the user decides.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rights {
    /// Its changes are kept, for the user to decide.
    pub write: bool,
    /// It has a shell, in the sandbox.
    pub run: bool,
    /// What it did alone and proved is committed without asking.
    pub commit: bool,
}

impl Rights {
    /// What the agent of a session may do.
    pub const ALL: Self = Self {
        write: true,
        run: true,
        commit: false,
    };
}

/// A teammate.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Agent {
    /// Unique in the team.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it is on the team.
    pub role: String,
    /// Its portrait, one of `FACES`.
    pub face: String,
    /// The colour behind it, under `HUES`.
    pub hue: usize,
    /// What it must do, each time.
    pub mission: String,
    /// What shows that it is done.
    pub done: String,
    /// A command that proves it, "" when none can.
    pub check: String,
    /// What wakes it up.
    pub wake: Wake,
    /// The folders it works in.
    pub projects: Vec<String>,
    /// What it may do.
    pub may: Rights,
    /// The model it works with, and its effort.
    pub mind: Mind,
    /// Minutes after which it gives up.
    pub limit: u32,
    /// It takes work. False for one that rests, or that was never started.
    pub on: bool,
    /// The user started it once.
    pub started: bool,
    /// Why it rests, when it stopped by itself.
    pub why: String,
    /// Failures in a row, when it woke up by itself.
    pub failures: u32,
    /// When it last woke up, or since when it waits to.
    pub woken: f64,
    /// The last commit it knows of, in each of its folders.
    pub seen: BTreeMap<String, String>,
}

/// What the user changes in an agent. What is absent stays as it is.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Change {
    /// Its name.
    pub name: Option<String>,
    /// What it is on the team.
    pub role: Option<String>,
    /// Its portrait.
    pub face: Option<String>,
    /// What it must do.
    pub mission: Option<String>,
    /// What shows that it is done.
    pub done: Option<String>,
    /// A command that proves it.
    pub check: Option<String>,
    /// What wakes it up.
    pub wake: Option<Wake>,
    /// The folders it works in.
    pub projects: Option<Vec<String>>,
    /// Its changes are kept.
    pub write: Option<bool>,
    /// It has a shell.
    pub run: Option<bool>,
    /// It commits without asking.
    pub commit: Option<bool>,
    /// The model it works with, "" for the one already loaded.
    pub model: Option<String>,
    /// How long it thinks, "" for the usual effort of the model.
    pub effort: Option<String>,
    /// Minutes after which it gives up.
    pub limit: Option<u32>,
}

impl Agent {
    /// It has a mission, and knows when it is done. No proof, no work alone.
    pub fn ready(&self) -> bool {
        !self.mission.trim().is_empty() && !self.done.trim().is_empty()
    }

    /// Changes it, `known` being the models there are. One that can no longer tell when it is done rests.
    pub fn change(&mut self, change: Change, known: &[Known], now: f64) -> Result<(), Refused> {
        let mind = MindChange {
            model: change.model,
            effort: change.effort,
        };
        if !mind.is_empty() {
            self.mind.change(&mind, known)?;
        }
        if let Some(face) = change.face {
            if !FACES.contains(&face.as_str()) {
                return Err(Refused("there is no such portrait"));
            }
            self.face = face;
        }
        if let Some(limit) = change.limit {
            if !LIMITS.contains(&limit) {
                return Err(Refused("there is no such limit"));
            }
            self.limit = limit;
        }
        if let Some(name) = change.name.map(|name| line(&name)) {
            self.name = if name.is_empty() {
                "New agent".into()
            } else {
                name
            };
        }
        for (field, given) in [
            (&mut self.role, change.role),
            (&mut self.check, change.check),
        ] {
            if let Some(given) = given {
                *field = line(&given);
            }
        }
        for (field, given) in [
            (&mut self.mission, change.mission),
            (&mut self.done, change.done),
        ] {
            if let Some(given) = given {
                *field = given.trim().to_owned();
            }
        }
        for (right, given) in [
            (&mut self.may.write, change.write),
            (&mut self.may.run, change.run),
            (&mut self.may.commit, change.commit),
        ] {
            *right = given.unwrap_or(*right);
        }
        // Nothing to commit without anything written.
        self.may.commit &= self.may.write;
        if let Some(projects) = change.projects {
            self.seen.retain(|project, _| projects.contains(project));
            self.projects = projects;
        }
        if let Some(wake) = change.wake.filter(|wake| *wake != self.wake) {
            self.wake = wake;
            self.wait(now);
        }
        if self.on && !self.ready() {
            self.rest(NOT_READY);
        }
        Ok(())
    }

    /// Puts it to work, or to rest.
    pub fn turn(&mut self, on: bool, now: f64) -> Result<(), Refused> {
        if !on {
            self.rest("");
            return Ok(());
        }
        if !self.ready() {
            return Err(Refused(NOT_READY));
        }
        (self.on, self.started, self.failures) = (true, true, 0);
        self.why.clear();
        self.wait(now);
        Ok(())
    }

    /// Counts how a work it woke up for ended. Too many failures in a row put it to rest.
    pub fn learn(&mut self, failed: bool, why: &str) {
        self.failures = if failed { self.failures + 1 } else { 0 };
        if self.failures >= FAILURES {
            self.rest(&format!(
                "It paused itself: {FAILURES} failures in a row. {why}"
            ));
        }
    }

    /// It takes no more work.
    fn rest(&mut self, why: &str) {
        self.on = false;
        self.why = why.trim().to_owned();
    }

    /// What happened before now does not wake it up.
    fn wait(&mut self, now: f64) {
        self.woken = now;
        self.seen.clear();
    }
}

/// A text on one line.
fn line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent() -> Agent {
        let mut agent = Agent {
            mission: "Test".into(),
            done: "They pass".into(),
            ..Agent::default()
        };
        agent.turn(true, 5.0).unwrap();
        agent
    }

    #[test]
    fn one_that_cannot_tell_when_it_is_done_does_not_work() {
        let mut agent = Agent::default();
        assert_eq!(agent.turn(true, 1.0), Err(Refused(NOT_READY)));
        agent = self::agent();
        assert!(agent.on && agent.started && agent.woken == 5.0);
        let change = Change {
            done: Some("  ".into()),
            ..Change::default()
        };
        agent.change(change, &[], 6.0).unwrap();
        assert!(!agent.on && agent.why == NOT_READY);
    }

    #[test]
    fn two_failures_in_a_row_put_it_to_rest() {
        let mut agent = agent();
        agent.learn(true, "no answer");
        agent.learn(false, "");
        agent.learn(true, "no answer");
        assert!(agent.on);
        agent.learn(true, "no answer");
        assert!(!agent.on);
        assert_eq!(
            agent.why,
            "It paused itself: 2 failures in a row. no answer"
        );
        agent.turn(true, 9.0).unwrap();
        assert_eq!((agent.failures, agent.why.as_str()), (0, ""));
    }

    #[test]
    fn a_change_keeps_what_it_does_not_name() {
        let mut agent = agent();
        agent.seen = [("a", "1"), ("b", "2")]
            .map(|(a, b)| (a.into(), b.into()))
            .into();
        let change = Change {
            name: Some(" Ada \n L ".into()),
            commit: Some(true),
            projects: Some(vec!["a".into()]),
            ..Change::default()
        };
        agent.change(change, &[], 7.0).unwrap();
        assert_eq!(
            (agent.name.as_str(), agent.mission.as_str()),
            ("Ada L", "Test")
        );
        assert!(!agent.may.commit, "it writes nothing");
        assert_eq!((agent.seen.len(), agent.woken), (1, 5.0));
        let wake = Change {
            wake: Some(Wake::Night),
            write: Some(true),
            commit: Some(true),
            ..Change::default()
        };
        agent.change(wake, &[], 8.0).unwrap();
        assert!(agent.may.commit && agent.woken == 8.0 && agent.seen.is_empty());
        let odd = |face: Option<&str>, limit| Change {
            face: face.map(Into::into),
            limit,
            ..Change::default()
        };
        assert!(agent.change(odd(Some("me.svg"), None), &[], 8.0).is_err());
        assert!(agent.change(odd(None, Some(0)), &[], 8.0).is_err());
        agent.change(odd(Some("owl"), Some(60)), &[], 8.0).unwrap();
    }
}
