//! What a conversation takes of the memory of its model: in one line, then part by part.

use serde::Serialize;

use crate::context::{Kind, Part, Piece, Room};
use crate::conversation::{Conversation, Usage};
use crate::text::{kilo, plural};

/// Most pieces of a part told by their name. The smaller ones are counted together.
const NAMED: usize = 5;

/// The line: how full the model is, and what the session cost so far.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Gauge {
    /// How much it holds: "159k of 200k", or "12k" when nobody knows how much it can.
    pub held: String,
    /// `None` when nobody knows how much it can hold.
    pub level: Option<Level>,
    /// It is being summed up.
    pub sums_up: bool,
    /// Tokens read and written since the start, with the share that was not read again when that is known.
    pub cost: String,
}

/// How full a model is, in hundredths.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Level {
    /// What is used.
    pub used: u64,
    /// Where it is summed up.
    pub tight: u64,
    /// It is there already.
    pub is_tight: bool,
}

/// What it is made of.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Makeup {
    /// How much it holds.
    pub held: String,
    /// Out of what.
    pub of: String,
    /// Its parts, the largest first.
    pub rows: Vec<Row>,
    /// Why it cannot be summed up now, "" when it can.
    pub blocked: &'static str,
    /// What to know of all this.
    pub foot: String,
}

/// One part, or a piece of one.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Row {
    /// What it is.
    pub name: String,
    /// How many there are, "" when that says nothing.
    pub count: String,
    /// Its tokens.
    pub size: String,
    /// Its share of what the model holds.
    pub share: String,
    /// The length of its bar, in hundredths of the longest one.
    pub width: u64,
    /// It is what is left.
    pub free: bool,
    /// What it is made of.
    pub rows: Vec<Row>,
}

impl Gauge {
    /// The line of a conversation. `None` before its first answer.
    pub fn of(c: &Conversation, room: Option<Room>) -> Option<Self> {
        let usage = c.usage.filter(|usage| usage.context > 0)?;
        let used = usage.context;
        Some(Self {
            held: room.map_or_else(
                || kilo(used),
                |room| format!("{} of {}", kilo(used), kilo(room.holds)),
            ),
            level: room.map(|room| Level {
                used: percent(used, room.holds).min(100),
                tight: percent(room.tight, room.holds),
                is_tight: used >= room.tight,
            }),
            sums_up: c.sums_up(),
            cost: format!(
                "{} in{} · {} out",
                kilo(usage.input),
                reused(usage),
                kilo(usage.output)
            ),
        })
    }
}

impl Makeup {
    /// The detail of a conversation. What its parts weigh is estimated: together they make what the server counted.
    pub fn of(c: &Conversation, parts: Vec<Part>, room: Option<Room>) -> Self {
        let used = c.usage.unwrap_or_default().context;
        let weight: u64 = parts.iter().map(|part| part.weight).sum();
        let tokens = |of: u64| of * used / weight.max(1);
        let free = room.map(|room| room.holds.saturating_sub(used));
        let largest = parts.iter().map(|part| tokens(part.weight)).max();
        let scale = Scale {
            of: room.map_or(used, |room| room.holds),
            longest: largest.max(free).unwrap_or_default(),
        };
        let mut parts = parts;
        parts.sort_by_key(|part| std::cmp::Reverse(part.weight));
        let mut rows: Vec<Row> = parts
            .into_iter()
            .map(|part| {
                let (name, count) = named(part.kind, part.count);
                let pieces = gathered(part.pieces).into_iter().map(|piece| {
                    let count = times(piece.count);
                    scale.row(&piece.name, count, tokens(piece.weight))
                });
                Row {
                    rows: pieces.collect(),
                    ..scale.row(name, count, tokens(part.weight))
                }
            })
            .collect();
        rows.extend(free.map(|free| Row {
            free: true,
            ..scale.row("Free", String::new(), free)
        }));
        let blocked = c.cannot_sum_up().unwrap_or_default();
        let mut foot = Vec::new();
        // The line above says it already.
        if !blocked.is_empty() && !c.sums_up() {
            foot.push(format!("{blocked}."));
        }
        foot.extend(room.map(|room| format!("Fennec sums up by itself at {}.", kilo(room.tight))));
        foot.push("Sizes by part are estimates.".into());
        Self {
            held: kilo(used),
            of: room.map_or_else(
                || "tokens. The model server does not say how many it can hold".into(),
                |room| format!("of {} tokens", kilo(room.holds)),
            ),
            rows,
            blocked,
            foot: foot.join(" "),
        }
    }
}

/// What the rows are measured against.
struct Scale {
    /// The tokens the shares are taken of.
    of: u64,
    /// The tokens of the longest bar.
    longest: u64,
}

impl Scale {
    /// A row without pieces.
    fn row(&self, name: &str, count: String, tokens: u64) -> Row {
        Row {
            name: name.into(),
            count,
            size: kilo(tokens),
            share: share(tokens, self.of),
            width: percent(tokens, self.longest),
            free: false,
            rows: Vec::new(),
        }
    }
}

/// How a part is called, and how many things are in it.
fn named(kind: Kind, count: usize) -> (&'static str, String) {
    match kind {
        Kind::Results => ("What its tools gave back", plural(count, "result")),
        Kind::Thoughts => ("Its thoughts", String::new()),
        Kind::Answers => ("Its answers", String::new()),
        Kind::Calls => ("What it asked its tools", plural(count, "call")),
        Kind::Standing => ("Fennec's rules and tools", String::new()),
        Kind::Pictures => ("Pictures", count.to_string()),
        Kind::Messages => ("Your messages", count.to_string()),
        Kind::Summary => ("Summary of the conversation", String::new()),
    }
}

/// The largest pieces, then the others together.
fn gathered(mut pieces: Vec<Piece>) -> Vec<Piece> {
    pieces.sort_by_key(|piece| std::cmp::Reverse(piece.weight));
    // One alone is as well told by its name.
    if pieces.len() > NAMED + 1 {
        let others = pieces.split_off(NAMED);
        pieces.push(Piece {
            name: "others".into(),
            weight: others.iter().map(|piece| piece.weight).sum(),
            count: others.iter().map(|piece| piece.count).sum(),
        });
    }
    pieces
}

/// How many times a tool was used, "" for what is not one.
fn times(count: usize) -> String {
    match count {
        0 => String::new(),
        1 => "once".into(),
        2 => "twice".into(),
        _ => format!("{count} times"),
    }
}

/// The share of what was read that the server still had. A server that never says it looks like one that reuses nothing:
/// nothing is claimed then.
fn reused(usage: Usage) -> String {
    match usage.reused {
        0 => String::new(),
        reused => format!(", {} reused", share(reused, usage.told)),
    }
}

/// Hundredths, never more than there are.
fn percent(part: u64, whole: u64) -> u64 {
    part * 100 / whole.max(1)
}

/// A share, in words: a small one is not nothing.
pub(super) fn share(part: u64, whole: u64) -> String {
    match percent(part, whole) {
        0 if part > 0 => "<1%".into(),
        percent => format!("{percent}%"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::Role;
    use crate::step::COMPACT;

    const ROOM: Room = Room {
        holds: 200_000,
        tight: 160_000,
    };

    fn holding(context: u64) -> Conversation {
        let mut c = Conversation {
            session: Some("s-1".into()),
            usage: Some(Usage {
                input: 11_000_000,
                output: 52_000,
                context,
                ..Usage::default()
            }),
            ..Conversation::default()
        };
        c.say(Role::Agent, "done", 1.0);
        c
    }

    fn part(kind: Kind, weight: u64, count: usize, pieces: &[(&str, u64, usize)]) -> Part {
        let piece = |&(name, weight, count): &(&str, u64, usize)| Piece {
            name: name.into(),
            weight,
            count,
        };
        Part {
            kind,
            weight,
            count,
            pieces: pieces.iter().map(piece).collect(),
        }
    }

    #[test]
    fn the_line_says_how_full_the_model_is() {
        let c = holding(159_258);
        let gauge = Gauge::of(&c, Some(ROOM)).unwrap();
        assert_eq!(gauge.held, "159k of 200k");
        assert_eq!(gauge.cost, "11.0M in · 52k out");
        let level = gauge.level.unwrap();
        assert_eq!((level.used, level.tight, level.is_tight), (79, 80, false));
        let full = Gauge::of(&holding(230_000), Some(ROOM)).unwrap();
        let level = full.level.unwrap();
        assert_eq!((level.used, level.is_tight), (100, true));
    }

    #[test]
    fn the_line_says_what_was_not_read_again_when_it_is_known() {
        let mut c = holding(8_000);
        let usage = c.usage.as_mut().unwrap();
        (usage.told, usage.reused) = (2_000_000, 1_840_000);
        let gauge = Gauge::of(&c, Some(ROOM)).unwrap();
        assert_eq!(gauge.cost, "11.0M in, 92% reused · 52k out");
    }

    #[test]
    fn the_line_says_used_against_max_not_a_share() {
        // 4% of 200k was "4%": the amounts are the news, the share is not.
        let small = Gauge::of(&holding(8_000), Some(ROOM)).unwrap();
        assert_eq!(small.held, "8.0k of 200k");
        let level = small.level.unwrap();
        assert_eq!((level.used, level.tight, level.is_tight), (4, 80, false));
        // Below one hundredth the share would be "<1%": the amount still says it.
        let tiny = Gauge::of(&holding(1_500), Some(ROOM)).unwrap();
        assert_eq!(tiny.held, "1.5k of 200k");
        assert_eq!(tiny.level.unwrap().used, 0);
        // Past the max, both amounts stand: neither is capped or turned into a share.
        let over = Gauge::of(&holding(230_000), Some(ROOM)).unwrap();
        assert_eq!(over.held, "230k of 200k");
        let level = over.level.unwrap();
        assert_eq!((level.used, level.is_tight), (100, true));
    }

    #[test]
    fn the_tight_mark_is_the_level_not_the_rounded_amount() {
        let at = Gauge::of(&holding(160_000), Some(ROOM)).unwrap();
        assert_eq!(at.held, "160k of 200k");
        let level = at.level.unwrap();
        assert_eq!((level.used, level.is_tight), (80, true));
        // One token under: the amount rounds up to the mark, the level does not.
        let under = Gauge::of(&holding(159_999), Some(ROOM)).unwrap();
        assert_eq!(under.held, "160k of 200k");
        let level = under.level.unwrap();
        assert_eq!((level.used, level.is_tight), (79, false));
        // The max comes from the room, not from a fixed 200k.
        let room = Room {
            holds: 128_000,
            tight: 100_000,
        };
        let half = Gauge::of(&holding(64_000), Some(room)).unwrap();
        assert_eq!(half.held, "64k of 128k");
        let level = half.level.unwrap();
        assert_eq!((level.used, level.tight, level.is_tight), (50, 78, false));
    }

    #[test]
    fn the_line_and_the_panel_tell_the_amount_differently() {
        // Unknown max: only the amount, in kilo form, never a share made up.
        let unknown = Gauge::of(&holding(1_500), None).unwrap();
        assert_eq!((unknown.held.as_str(), unknown.level), ("1.5k", None));
        // The panel said "159k of 200k tokens" through held + of: it does not take the line's "of".
        let c = holding(159_258);
        let gauge = Gauge::of(&c, Some(ROOM)).unwrap();
        let told = Makeup::of(&c, Vec::new(), Some(ROOM));
        assert_eq!(
            (gauge.held.as_str(), told.held.as_str(), told.of.as_str()),
            ("159k of 200k", "159k", "of 200k tokens")
        );
    }

    #[test]
    fn a_share_nobody_can_tell_is_not_made_up() {
        let gauge = Gauge::of(&holding(12_345), None).unwrap();
        assert_eq!((gauge.held.as_str(), gauge.level), ("12k", None));
        assert_eq!(Gauge::of(&holding(0), None), None);
        assert_eq!(Gauge::of(&Conversation::default(), Some(ROOM)), None);
        let told = Makeup::of(&holding(12_345), Vec::new(), None);
        assert!(told.of.contains("does not say") && told.rows.is_empty());
        assert_eq!(told.foot, "Sizes by part are estimates.");
    }

    #[test]
    fn the_parts_make_what_the_server_counted_and_the_largest_comes_first() {
        // Estimated at half of what it is.
        let parts = vec![
            part(Kind::Messages, 5_000, 3, &[]),
            part(
                Kind::Results,
                40_000,
                9,
                &[("read", 10_000, 1), ("web_search", 30_000, 8)],
            ),
            part(Kind::Summary, 5_000, 1, &[]),
        ];
        let told = Makeup::of(&holding(100_000), parts, Some(ROOM));
        let rows: Vec<_> = told
            .rows
            .iter()
            .map(|row| {
                (
                    row.name.as_str(),
                    row.count.as_str(),
                    row.size.as_str(),
                    row.share.as_str(),
                    row.width,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("What its tools gave back", "9 results", "80k", "40%", 80),
                ("Your messages", "3", "10k", "5%", 10),
                ("Summary of the conversation", "", "10k", "5%", 10),
                ("Free", "", "100k", "50%", 100),
            ]
        );
        let pieces = &told.rows[0].rows;
        assert_eq!(
            (pieces[0].name.as_str(), pieces[0].count.as_str()),
            ("web_search", "8 times")
        );
        assert_eq!(
            (pieces[1].size.as_str(), pieces[1].count.as_str()),
            ("20k", "once")
        );
        assert!(told.rows[3].free && told.blocked.is_empty());
        assert_eq!(
            (told.held.as_str(), told.of.as_str()),
            ("100k", "of 200k tokens")
        );
        assert_eq!(
            told.foot,
            "Fennec sums up by itself at 160k. Sizes by part are estimates."
        );
    }

    #[test]
    fn small_pieces_are_counted_together() {
        let named = |count: u64| {
            let pieces = (1..=count).map(|weight| Piece {
                name: format!("tool{weight}"),
                weight,
                count: 1,
            });
            let kept = gathered(pieces.collect());
            let last = kept.last().unwrap();
            (kept.len(), last.name.clone(), last.weight, last.count)
        };
        assert_eq!(named(6), (6, "tool1".into(), 1, 1));
        assert_eq!(named(8), (6, "others".into(), 6, 3));
    }

    #[test]
    fn why_it_cannot_be_summed_up_is_said_once() {
        let mut c = holding(5_000);
        let told = |c: &Conversation| Makeup::of(c, Vec::new(), Some(ROOM));
        assert!(
            told(&c)
                .foot
                .starts_with("Too short to gain anything. Fennec")
        );
        (c.busy, c.activity) = (true, COMPACT.into());
        assert!(Gauge::of(&c, Some(ROOM)).unwrap().sums_up);
        let told = told(&c);
        assert_eq!(told.blocked, "It is summing up");
        assert!(told.foot.starts_with("Fennec"), "the line says it already");
    }
}
