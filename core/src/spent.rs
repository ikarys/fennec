//! What was spent, turn by turn: kept apart from the sessions and the works, so that nothing is lost when one is deleted.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::conversation::{Conversation, Message, Role, Usage};

/// The most that one pause of the user counts for, in milliseconds: after that, they were away.
const LONGEST_PAUSE: f64 = 600_000.0;

/// What was spent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spent {
    /// By the agents in the sessions, from each request to its answer, in milliseconds.
    pub agent: u64,
    /// The same in the works of the factory.
    pub factory: u64,
    /// By the user, to read an answer and reply, in milliseconds.
    pub user: u64,
    /// Tokens read.
    pub input: u64,
    /// Tokens written.
    pub output: u64,
    /// The part of `input` whose server was heard on what it reused.
    pub told: u64,
    /// The part of `told` that was not read again: the server still had it.
    pub reused: u64,
}

impl Spent {
    /// Adds to it. The counts come from files that the agent can reach: absurd ones must not stop the program.
    pub fn add(&mut self, more: Self) {
        for (sum, more) in [
            (&mut self.agent, more.agent),
            (&mut self.factory, more.factory),
            (&mut self.user, more.user),
            (&mut self.input, more.input),
            (&mut self.output, more.output),
            (&mut self.told, more.told),
            (&mut self.reused, more.reused),
        ] {
            *sum = sum.saturating_add(more);
        }
    }
}

/// One line of the ledger: what one turn took.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// When it ended, in Unix seconds.
    pub at: f64,
    /// The key of its project.
    pub project: String,
    /// Who worked, as `tool:model`. "" for what is older than the ledger.
    pub model: String,
    /// What it took.
    #[serde(flatten)]
    pub spent: Spent,
}

/// What of a conversation is in the total of its project already.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Counted {
    /// Its tokens.
    pub usage: Usage,
    /// When the last reply that was counted was said, in Unix seconds.
    pub until: f64,
}

/// The total of each project, by its key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Totals(BTreeMap<String, Spent>);

impl Totals {
    /// Adds to the total of a project.
    pub fn add(&mut self, project: &str, more: Spent) {
        self.0.entry(project.into()).or_default().add(more);
    }

    /// The total of a project.
    pub fn of(&self, project: &str) -> Spent {
        self.0.get(project).copied().unwrap_or_default()
    }

    /// Drops the total of a project that leaves.
    pub fn forget(&mut self, project: &str) {
        self.0.remove(project);
    }
}

impl Conversation {
    /// What was spent here since it was last counted, `took` milliseconds of work included, and what is counted then.
    pub fn spent_since(&self, took: u64) -> (Spent, Counted) {
        let before = self.counted.unwrap_or_default();
        let (now, then) = (self.usage.unwrap_or_default(), before.usage);
        let (agent, factory) = if self.is_work() { (0, took) } else { (took, 0) };
        let spent = Spent {
            agent,
            factory,
            user: replies(&self.messages, before.until),
            input: now.input.saturating_sub(then.input),
            output: now.output.saturating_sub(then.output),
            told: now.told.saturating_sub(then.told),
            reused: now.reused.saturating_sub(then.reused),
        };
        let counted = Counted {
            usage: Usage {
                input: now.input.max(then.input),
                output: now.output.max(then.output),
                told: now.told.max(then.told),
                reused: now.reused.max(then.reused),
                context: now.context,
            },
            until: self.said_until().max(before.until),
        };
        (spent, counted)
    }

    /// When the user last spoke, 0 for never.
    pub(crate) fn said_until(&self) -> f64 {
        let said = self.messages.iter().filter(|m| m.role == Role::User);
        said.map(|message| message.at).fold(0.0, f64::max)
    }
}

/// How long the user took to read and reply, for what they said after `until`, in milliseconds.
fn replies(messages: &[Message], until: f64) -> u64 {
    let (mut total, mut since) = (0.0, None);
    for message in messages {
        match message.role {
            Role::Agent => since = Some(message.at),
            // What Fennec says stands for the answer when there is none.
            Role::System => since = since.or(Some(message.at)),
            // Said while the agent worked: nobody waited.
            Role::User if message.midway => {}
            Role::User => {
                let answered = since.take().filter(|_| message.at > until);
                total += answered.map_or(0.0, |answered| {
                    ((message.at - answered) * 1000.0).clamp(0.0, LONGEST_PAUSE)
                });
            }
        }
    }
    total as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn talked() -> Conversation {
        let mut c = Conversation::new("c".into(), None, 0.0);
        c.say(Role::User, "one", 100.0);
        c.say(Role::Agent, "1", 200.0);
        c.say(Role::System, "Accepted", 220.0);
        c.say(Role::User, "two", 230.0);
        c.usage = Some(Usage {
            input: 10,
            output: 5,
            told: 8,
            reused: 6,
            context: 0,
        });
        c
    }

    #[test]
    fn what_was_counted_is_never_counted_again() {
        let mut c = talked();
        let (spent, counted) = c.spent_since(7);
        let first = Spent {
            agent: 7,
            factory: 0,
            user: 30_000,
            input: 10,
            output: 5,
            told: 8,
            reused: 6,
        };
        assert_eq!(spent, first);
        c.counted = Some(counted);
        assert_eq!(c.spent_since(0).0, Spent::default());

        c.say(Role::Agent, "2", 300.0);
        c.messages.push(Message {
            midway: true,
            ..Message::new(Role::User, "by the way", 310.0)
        });
        c.say(Role::User, "the day after", 90_000.0);
        c.usage.as_mut().unwrap().input = 12;
        let (spent, _) = c.spent_since(0);
        assert_eq!((spent.user, spent.input, spent.output), (600_000, 2, 0));
    }

    #[test]
    fn a_count_that_goes_down_or_a_clock_set_back_takes_nothing_away() {
        let mut c = talked();
        c.counted = Some(c.spent_since(0).1);
        c.usage = None;
        let (spent, counted) = c.spent_since(0);
        assert_eq!((spent, Some(counted)), (Spent::default(), c.counted));
        c.say(Role::Agent, "2", 900.0);
        c.say(Role::User, "back in time", 800.0);
        assert_eq!(c.spent_since(0).0.user, 0);
    }

    #[test]
    fn projects_add_up_apart_and_absurd_counts_stop_nothing() {
        let (mut totals, input) = (Totals::default(), u64::MAX);
        let more = Spent {
            input,
            ..Spent::default()
        };
        totals.add("/h/a", more);
        totals.add("/h/a", more);
        assert_eq!((totals.of("/h/a"), totals.0.len()), (more, 1));
        totals.forget("/h/a");
        assert_eq!(totals, Totals::default());
    }
}
