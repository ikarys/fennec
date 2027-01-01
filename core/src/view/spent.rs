//! What a project took, as its popup shows it.

use serde::Serialize;

use crate::spent::Spent;
use crate::text::{kilo, lasted};

/// The total of a project. Only what is known is there: old answers did not keep their time.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Bill {
    /// The time, then the tokens. Empty before anything was spent.
    pub counts: Vec<Count>,
    /// What is in these counts, "" without any.
    pub foot: &'static str,
}

/// One thing that was spent, and by whom or for what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Count {
    /// What it is.
    pub name: &'static str,
    /// Its drawing.
    pub icon: &'static str,
    /// All of it.
    pub total: String,
    /// What it is made of.
    pub parts: Vec<Part>,
}

/// A part of a count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    /// What gives it its colour.
    pub kind: Kind,
    /// What it is.
    pub name: &'static str,
    /// How much.
    pub amount: String,
    /// Its share of the count, in hundredths.
    pub width: u64,
}

/// What a part is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Time of the agents in the sessions.
    Sessions,
    /// Time of the agents in the factory.
    Factory,
    /// Time of the user.
    You,
    /// Tokens read that the server still had.
    Cached,
    /// The other tokens read.
    Read,
    /// Tokens written.
    Written,
}

/// What a part is, its name, and how much of it there is.
pub(super) type Amount = (Kind, &'static str, u64);

/// The time that was spent, by whom.
pub(super) fn time(spent: Spent) -> [Amount; 3] {
    [
        (Kind::Sessions, "Sessions", spent.agent),
        (Kind::Factory, "Factory", spent.factory),
        (Kind::You, "You", spent.user),
    ]
}

/// The tokens that were spent, on what. A server that does not say what it reuses has all of them read.
pub(super) fn tokens(spent: Spent) -> [Amount; 3] {
    let cached = spent.reused.min(spent.input);
    let read = if cached > 0 { "Read anew" } else { "Read" };
    [
        (Kind::Cached, "From cache", cached),
        (Kind::Read, read, spent.input - cached),
        (Kind::Written, "Written", spent.output),
    ]
}

impl Bill {
    /// Tells a total.
    pub fn of(spent: Spent) -> Self {
        let (time, tokens) = (time(spent), tokens(spent));
        let counts = [
            Count::of("Time", "clock", &time, minutes),
            Count::of("Tokens", "layers", &tokens, kilo),
        ];
        let counts: Vec<Count> = counts.into_iter().flatten().collect();
        Self {
            foot: if counts.is_empty() {
                ""
            } else {
                "Deleted sessions and works included"
            },
            counts,
        }
    }
}

impl Count {
    /// Adds up what is known, `None` when nothing is.
    fn of(
        name: &'static str,
        icon: &'static str,
        parts: &[Amount],
        say: fn(u64) -> String,
    ) -> Option<Self> {
        let all = parts
            .iter()
            .fold(0, |sum: u64, (.., one)| sum.saturating_add(*one));
        let known = parts.iter().filter(|(.., one)| *one > 0);
        let parts = known.map(|&(kind, name, one)| Part {
            kind,
            name,
            amount: say(one),
            width: (one as f64 / all as f64 * 100.0).round() as u64,
        });
        (all > 0).then(|| Self {
            name,
            icon,
            total: say(all),
            parts: parts.collect(),
        })
    }
}

/// A time without its seconds, once there is a minute: they would only take room.
pub(super) fn minutes(ms: u64) -> String {
    lasted(if ms < 60_000 {
        ms
    } else {
        ms.saturating_add(30_000) / 60_000 * 60_000
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The counts in short: each total, then its parts.
    fn told(spent: Spent) -> Vec<String> {
        let counts = Bill::of(spent).counts.into_iter();
        let counts = counts.map(|count| {
            let parts = count.parts.iter();
            let parts =
                parts.map(|part| format!(", {} {} {}%", part.name, part.amount, part.width));
            format!(
                "{} {}{}",
                count.name,
                count.total,
                parts.collect::<String>()
            )
        });
        counts.collect()
    }

    #[test]
    fn a_total_says_who_took_the_time_and_where_the_tokens_went() {
        let spent = Spent {
            agent: 500_000,
            factory: 6_000_000,
            user: 42_000,
            input: 295_300_000,
            output: 1_930_000,
            told: 295_300_000,
            reused: 289_000_000,
        };
        assert_eq!(
            told(spent),
            [
                "Time 1 h 49 min, Sessions 8 min 8%, Factory 1 h 40 min 92%, You 42 s 1%",
                "Tokens 297.2M, From cache 289.0M 97%, Read anew 6.3M 2%, Written 1.9M 1%"
            ]
        );
    }

    #[test]
    fn what_is_not_known_is_not_told() {
        assert_eq!(Bill::of(Spent::default()), Bill::default());
        let input = 1500;
        let spent = Spent {
            input,
            ..Spent::default()
        };
        assert_eq!(told(spent), ["Tokens 1.5k, Read 1.5k 100%"]);
        let absurd = Spent {
            input: u64::MAX,
            output: u64::MAX,
            reused: u64::MAX,
            ..Spent::default()
        };
        assert_eq!(told(absurd).len(), 1);
    }
}
