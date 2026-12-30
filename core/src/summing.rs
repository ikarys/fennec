//! Summing a conversation up when the user asks for it, to free the memory of its model.

use crate::conversation::{Conversation, Phase, Refused, Role};
use crate::step::COMPACT;
use crate::text::kilo;

/// Fewer tokens than this are hardly more than the rules and the tools, which no summary makes smaller.
const WORTH: u64 = 12_000;

impl Conversation {
    /// Its model sums it up: the user asked for it, or it was about to be too long.
    pub fn sums_up(&self) -> bool {
        self.busy && self.activity == COMPACT
    }

    /// It is summed up because the user asked for it, and not in the middle of an answer.
    pub(crate) fn sums_up_alone(&self) -> bool {
        self.sums_up()
            && self
                .messages
                .last()
                .is_none_or(|last| last.role != Role::User)
    }

    /// Why it cannot be summed up now, `None` when it can.
    pub fn cannot_sum_up(&self) -> Option<&'static str> {
        if self.sums_up() {
            return Some("It is summing up");
        }
        if self.job.is_some() {
            return Some("An agent of the factory sums up by itself");
        }
        if self.at_rest().is_err() || self.phase == Phase::Framing {
            return Some("Compact waits for the end of its answer");
        }
        if self.session.is_none() {
            return Some("Nothing was said yet");
        }
        if self.messages.last().is_some_and(|last| last.summed) {
            return Some("Just summed up, nothing more to gain");
        }
        let held = self.usage.unwrap_or_default().context;
        (held < WORTH).then_some("Too short to gain anything")
    }

    /// The model starts to sum it up. Gives how many tokens it holds until then.
    pub fn begin_summary(&mut self) -> Result<u64, Refused> {
        if let Some(why) = self.cannot_sum_up() {
            return Err(Refused(why));
        }
        self.busy = true;
        self.activity = COMPACT.into();
        Ok(self.usage.unwrap_or_default().context)
    }

    /// Says that it was summed up: it held this many tokens before.
    pub fn end_summary(&mut self, before: u64, now: f64) {
        let after = self.usage.unwrap_or_default().context;
        let said = format!("Summed up: {} → {} tokens", kilo(before), kilo(after));
        self.say(Role::System, said, now);
        if let Some(message) = self.messages.last_mut() {
            message.summed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::Usage;
    use crate::factory::job::Job;

    /// A conversation at rest that holds this many tokens.
    fn holding(context: u64) -> Conversation {
        let mut c = Conversation {
            session: Some("s-1".into()),
            usage: Some(Usage {
                context,
                ..Usage::default()
            }),
            ..Conversation::default()
        };
        c.say(Role::User, "go", 1.0);
        c.say(Role::Agent, "done", 2.0);
        c
    }

    #[test]
    fn it_is_summed_up_once_and_says_what_it_freed() {
        let mut c = holding(159_258);
        let before = c.begin_summary().unwrap();
        assert!(c.sums_up() && c.busy);
        assert_eq!(c.begin_summary(), Err(Refused("It is summing up")));
        c.rest();
        c.usage = Some(Usage {
            context: 9_300,
            ..Usage::default()
        });
        c.end_summary(before, 3.0);
        let last = c.messages.last().unwrap();
        assert_eq!(last.text, "Summed up: 159k → 9.3k tokens");
        assert!(last.summed && c.cannot_sum_up().unwrap().starts_with("Just"));
        c.say(Role::User, "next", 4.0);
        assert!(c.cannot_sum_up().unwrap().starts_with("Too short"));
    }

    #[test]
    fn why_it_cannot_be_is_said() {
        let refused = |change: &dyn Fn(&mut Conversation)| {
            let mut c = holding(50_000);
            assert_eq!(c.cannot_sum_up(), None);
            change(&mut c);
            c.begin_summary().unwrap_err().0
        };
        let waits = "Compact waits for the end of its answer";
        assert_eq!(refused(&|c| c.busy = true), waits);
        assert_eq!(refused(&|c| c.phase = Phase::Queued), waits);
        assert_eq!(refused(&|c| c.phase = Phase::Framing), waits);
        assert_eq!(refused(&|c| c.session = None), "Nothing was said yet");
        assert!(refused(&|c| c.job = Some(Job::default())).contains("factory"));
    }

    #[test]
    fn a_restart_does_not_ask_to_say_again_what_was_answered() {
        let mut c = holding(50_000);
        c.begin_summary().unwrap();
        assert!(c.recover(3.0) && !c.busy);
        let said = |c: &Conversation| c.messages.last().unwrap().text.clone();
        assert_eq!(said(&c), "Not summed up: interrupted by a restart.");
        c.say(Role::User, "more", 4.0);
        (c.busy, c.activity) = (true, COMPACT.into());
        c.recover(5.0);
        assert!(said(&c).starts_with("The answer was interrupted"));
    }
}
