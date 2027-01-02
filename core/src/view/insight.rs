//! What all the projects took, day by day, by project and by model.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::spent::{Line, Spent};
use crate::text::kilo;
use crate::view::context::share;
use crate::view::entry::Project;
use crate::view::pick::Pick;
use crate::view::spent::{Amount, Bill, Count, Kind, minutes, time, tokens};

/// How far back one looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum Period {
    /// Seven days, today included.
    #[serde(rename = "7")]
    Week,
    /// Thirty days.
    #[default]
    #[serde(rename = "30")]
    Month,
    /// Ninety days.
    #[serde(rename = "90")]
    Quarter,
    /// Since the first turn.
    #[serde(rename = "all")]
    All,
}

impl Period {
    /// Each one, as it is asked and as it is told.
    const EACH: [(Self, &'static str, &'static str); 4] = [
        (Self::Week, "7", "7 days"),
        (Self::Month, "30", "30 days"),
        (Self::Quarter, "90", "90 days"),
        (Self::All, "all", "All"),
    ];

    /// How many days it holds, `None` for all there are.
    pub fn days(self) -> Option<u8> {
        match self {
            Self::Week => Some(7),
            Self::Month => Some(30),
            Self::Quarter => Some(90),
            Self::All => None,
        }
    }
}

/// What is looked at.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Look {
    /// How far back.
    pub period: Period,
    /// The key of the only project to look at, "" for all.
    pub project: String,
}

/// A day or a month of the period. It lasts until the next one.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    /// When it starts, in Unix seconds.
    pub start: f64,
    /// Its name.
    pub name: String,
    /// What is written under its bar, "" when there is no room.
    pub label: String,
}

/// The whole page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Insight {
    /// The periods there are.
    pub periods: Vec<Pick>,
    /// The projects there are, whatever the period.
    pub projects: Vec<Pick>,
    /// Each count, with its bars.
    pub charts: Vec<Chart>,
    /// What was spent by project, then by model. Without the ones that say nothing.
    pub tables: Vec<Table>,
    /// Why there is nothing, "" when there is something.
    pub empty: &'static str,
}

/// A count over the period.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Chart {
    /// All of it.
    #[serde(flatten)]
    pub count: Count,
    /// What the highest bar comes to, and what they are drawn up to when that one is cut.
    pub scale: String,
    /// Its bars, the oldest first.
    pub bars: Vec<Bar>,
}

/// What was spent in a day or a month.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bar {
    /// What is written under it.
    pub label: String,
    /// All it says, in words.
    pub title: String,
    /// It goes on over what is drawn.
    pub cut: bool,
    /// What it is made of, from the bottom.
    pub parts: Vec<Level>,
}

/// A part of a bar.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Level {
    /// What gives it its colour.
    pub kind: Kind,
    /// Its height, in hundredths of what the bars are drawn up to.
    pub height: f64,
}

/// What was spent, by one thing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Table {
    /// What its rows are.
    pub name: &'static str,
    /// A row can be looked at alone.
    pub opens: bool,
    /// Its rows, the longest time first.
    pub rows: Vec<Row>,
}

/// A project or a model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    /// What tells it from the others.
    pub key: String,
    /// Its name.
    pub name: String,
    /// Where it is, or what runs it.
    pub with: String,
    /// The time of its agents.
    pub time: String,
    /// Tokens read.
    pub read: String,
    /// The share of them that the server still had, "—" when none said it.
    pub cached: String,
    /// Tokens written.
    pub written: String,
}

/// How many times the usual bar the others are drawn up to: one big day would flatten all of them.
const OVER: u64 = 8;
/// Bars needed to tell a usual one.
const ENOUGH: usize = 4;

/// What is said of an amount that is not known.
const UNKNOWN: &str = "—";

/// How what was spent is told apart.
type Split = fn(Spent) -> [Amount; 3];
/// How an amount is written.
type Say = fn(u64) -> String;

impl Insight {
    /// Adds up the lines of the period. The slots hold all of it, the oldest first.
    pub fn of(lines: &[Line], look: &Look, slots: &[Slot]) -> Self {
        let from = match (look.period, slots.first()) {
            (Period::All, _) | (_, None) => f64::NEG_INFINITY,
            (_, Some(slot)) => slot.start,
        };
        let mine = |line: &&Line| look.project.is_empty() || line.project == look.project;
        let (mut all, mut spent) = (Spent::default(), vec![Spent::default(); slots.len()]);
        let (mut projects, mut models) = (BTreeMap::new(), BTreeMap::new());
        for line in lines.iter().filter(mine).filter(|line| line.at >= from) {
            all.add(line.spent);
            // A clock that was set back leaves turns after today: they go with the last bar.
            let slot = slots.partition_point(|slot| slot.start <= line.at);
            if let Some(slot) = spent.get_mut(slot.saturating_sub(1)) {
                slot.add(line.spent);
            }
            for (sums, key) in [(&mut projects, &line.project), (&mut models, &line.model)] {
                let sum: &mut Spent = sums.entry(key.as_str()).or_default();
                sum.add(line.spent);
            }
        }
        let charts = Bill::of(all).counts.into_iter().map(|count| {
            let (parts, say): (Split, Say) = match count.name {
                "Time" => (time, minutes),
                _ => (tokens, kilo),
            };
            let bars: Vec<_> = spent.iter().map(|spent| parts(*spent)).collect();
            let sums: Vec<_> = bars.iter().map(sum).collect();
            let highest = sums.iter().copied().max().unwrap_or_default();
            let top = top(sums);
            Chart {
                count,
                scale: if top < highest {
                    format!("Highest {}, drawn up to {}", say(highest), say(top))
                } else {
                    format!("Highest {}", say(highest))
                },
                bars: levels(slots, &bars, top, say),
            }
        });
        // One project alone has nothing to be compared with.
        let projects = look.project.is_empty().then(|| Table {
            name: "Project",
            opens: true,
            rows: rows(projects, of_project),
        });
        let models = Table {
            name: "Model",
            opens: false,
            rows: rows(models, of_model),
        };
        let tables = projects.into_iter().chain([models]);
        Self {
            periods: Period::EACH
                .map(|(period, value, label)| Pick::new(value, label, period == look.period))
                .into(),
            projects: known(lines, &look.project),
            charts: charts.collect(),
            tables: tables.filter(|table| !table.rows.is_empty()).collect(),
            empty: if all == Spent::default() {
                "No turn ended in this period"
            } else {
                ""
            },
        }
    }
}

/// Every project that took something, by name, after the choice of all of them.
fn known(lines: &[Line], chosen: &str) -> Vec<Pick> {
    let keys: BTreeMap<&str, ()> = lines.iter().map(|line| (&*line.project, ())).collect();
    let mut picks: Vec<Pick> = keys
        .into_keys()
        .map(|key| Pick::new(key, Project::named(key).label, key == chosen))
        .collect();
    picks.sort_by_key(|pick| pick.label.to_lowercase());
    picks.insert(0, Pick::new("", "All projects", chosen.is_empty()));
    picks
}

/// All that a bar holds.
fn sum(parts: &[Amount; 3]) -> u64 {
    let amounts = parts.iter().map(|(.., amount)| *amount);
    amounts.fold(0, u64::saturating_add)
}

/// What the bars are drawn up to: the highest one, unless it is far over the usual one.
fn top(mut sums: Vec<u64>) -> u64 {
    sums.retain(|sum| *sum > 0);
    sums.sort_unstable();
    let highest = sums.last().copied().unwrap_or_default();
    let usual = sums.get(sums.len() / 2).copied().unwrap_or_default();
    let most = usual.saturating_mul(OVER);
    if sums.len() < ENOUGH || highest <= most {
        return highest;
    }
    let near = sums.into_iter().rfind(|sum| *sum <= most);
    // A usual bar never looks like one that is cut.
    near.unwrap_or_default().max(usual.saturating_mul(2))
}

/// The bars of a count, as high as they are beside what they are drawn up to.
fn levels(slots: &[Slot], bars: &[[Amount; 3]], top: u64, say: Say) -> Vec<Bar> {
    let bars = slots.iter().zip(bars).map(|(slot, parts)| {
        let known = parts.iter().filter(|(.., amount)| *amount > 0);
        let said = known
            .clone()
            .map(|(_, name, amount)| format!("{name} {}", say(*amount)));
        let said: Vec<String> = said.collect();
        // One that is cut keeps its proportions.
        let whole = sum(parts).max(top).max(1) as f64;
        Bar {
            label: slot.label.clone(),
            title: match said.len() {
                0 => format!("{}: nothing", slot.name),
                _ => format!("{}: {} ({})", slot.name, say(sum(parts)), said.join(", ")),
            },
            cut: sum(parts) > top,
            parts: known
                .map(|(kind, _, amount)| Level {
                    kind: *kind,
                    height: (*amount as f64 / whole * 1000.0).round() / 10.0,
                })
                .collect(),
        }
    });
    bars.collect()
}

/// The rows of a table, without those where no agent is known to have worked.
fn rows(sums: BTreeMap<&str, Spent>, name: fn(&str) -> (String, String)) -> Vec<Row> {
    let took = |spent: &Spent| spent.agent.saturating_add(spent.factory);
    let worked = |spent: &Spent| took(spent) > 0 || spent.input > 0 || spent.output > 0;
    let mut sums: Vec<_> = sums.into_iter().filter(|(_, sum)| worked(sum)).collect();
    sums.sort_by_key(|(_, spent)| std::cmp::Reverse((took(spent), spent.input)));
    let rows = sums.into_iter().map(|(key, spent)| {
        let (name, with) = name(key);
        let known = |amount, say: Say| match amount {
            0 => UNKNOWN.into(),
            amount => say(amount),
        };
        Row {
            key: key.into(),
            name,
            with,
            time: known(took(&spent), minutes),
            read: known(spent.input, kilo),
            // A server that never says it looks like one that reuses nothing: nothing is claimed then.
            cached: match spent.reused.min(spent.told) {
                0 => UNKNOWN.into(),
                reused => share(reused, spent.told),
            },
            written: known(spent.output, kilo),
        }
    });
    rows.collect()
}

/// The name of a project, and its folder.
fn of_project(key: &str) -> (String, String) {
    let project = Project::named(key);
    (project.label, project.folder)
}

/// The name of a model, and what works with it.
fn of_model(by: &str) -> (String, String) {
    match by.split_once(':') {
        Some((tool, model)) => (model.into(), tool.into()),
        None => (
            "Earlier turns".into(),
            "Their model was not noted yet".into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: f64 = 86_400.0;

    fn line(day: f64, project: &str, model: &str, spent: Spent) -> Line {
        Line {
            at: day * DAY + 60.0,
            project: project.into(),
            model: model.into(),
            spent,
        }
    }

    /// Days 1 and 2.
    fn slots() -> Vec<Slot> {
        let slot = |day: f64| Slot {
            start: day * DAY,
            name: format!("day {day}"),
            label: String::new(),
        };
        vec![slot(1.0), slot(2.0)]
    }

    fn lines() -> Vec<Line> {
        let talked = Spent {
            agent: 60_000,
            user: 60_000,
            input: 1000,
            output: 100,
            told: 1000,
            reused: 900,
            ..Spent::default()
        };
        let worked = Spent {
            factory: 240_000,
            input: 500,
            ..Spent::default()
        };
        vec![
            line(0.0, "/h/old", "", talked),
            line(1.0, "/h/shop", "Fennec:glimmer", talked),
            line(2.0, "/h/api", "Claude Code:opus", worked),
            // Nobody but the user: it has no row.
            line(
                2.0,
                "/h/read",
                "",
                Spent {
                    user: 60_000,
                    ..Spent::default()
                },
            ),
            // After today: the clock was set back.
            line(9.0, "/h/shop", "Fennec:glimmer", talked),
        ]
    }

    fn look(period: Period, project: &str) -> Insight {
        let look = Look {
            period,
            project: project.into(),
        };
        Insight::of(&lines(), &look, &slots())
    }

    /// A table in short.
    fn told(table: &Table) -> Vec<String> {
        let rows = table.rows.iter();
        rows.map(|row| {
            [
                &row.name,
                &row.with,
                &row.time,
                &row.read,
                &row.cached,
                &row.written,
            ]
            .map(String::as_str)
            .join("|")
        })
        .collect()
    }

    #[test]
    fn a_period_adds_up_its_own_turns_by_day_by_project_and_by_model() {
        let page = look(Period::Week, "");
        let totals: Vec<&str> = page.charts.iter().map(|one| &*one.count.total).collect();
        assert_eq!(totals, ["9 min", "2.7k"]);
        let titles: Vec<&str> = page.charts[0].bars.iter().map(|bar| &*bar.title).collect();
        let first = "day 1: 2 min (Sessions 1 min, You 1 min)";
        let last = "day 2: 7 min (Sessions 1 min, Factory 4 min, You 2 min)";
        assert_eq!(titles, [first, last]);
        let heights: Vec<f64> = page.charts[0].bars[1]
            .parts
            .iter()
            .map(|p| p.height)
            .collect();
        assert_eq!(heights, [14.3, 57.1, 28.6]);
        assert_eq!(page.charts[0].scale, "Highest 7 min");
        assert_eq!(
            told(&page.tables[0]),
            [
                "api|/h/api|4 min|500|—|—",
                "shop|/h/shop|2 min|2.0k|90%|200"
            ]
        );
        assert_eq!(
            told(&page.tables[1]),
            [
                "opus|Claude Code|4 min|500|—|—",
                "glimmer|Fennec|2 min|2.0k|90%|200"
            ]
        );
        assert_eq!(page.empty, "");
    }

    #[test]
    fn all_holds_what_is_older_and_one_project_is_looked_at_alone() {
        let page = look(Period::All, "/h/old");
        assert_eq!(page.charts[1].count.total, "1.1k");
        let names: Vec<&str> = page.tables.iter().map(|table| table.name).collect();
        assert_eq!(names, ["Model"]);
        assert_eq!(page.tables[0].rows[0].name, "Earlier turns");
        let picks: Vec<_> = page.projects.iter().map(|p| (&*p.label, p.on)).collect();
        assert_eq!(
            picks,
            [
                ("All projects", false),
                ("api", false),
                ("old", true),
                ("read", false),
                ("shop", false)
            ]
        );
    }

    #[test]
    fn one_big_day_does_not_flatten_the_others() {
        assert_eq!(top(vec![0, 1, 2, 3, 8]), 8, "nothing is cut near the usual");
        assert_eq!(top(vec![1, 90]), 90, "two bars tell no usual one");
        assert_eq!(top(vec![10, 10, 0, 10, 60, 900]), 60);
        assert_eq!(top(vec![10, 10, 10, 10, 900]), 20);
        assert_eq!(top(Vec::new()), 0);
        let slot = |at| Slot {
            start: at,
            name: "day".into(),
            label: String::new(),
        };
        let bar = |mine, yours| {
            let mut bar = time(Spent::default());
            (bar[0].2, bar[2].2) = (mine, yours);
            bar
        };
        let bars = levels(
            &[slot(1.0), slot(2.0)],
            &[bar(30, 90), bar(5, 0)],
            20,
            minutes,
        );
        let drawn: Vec<_> = bars
            .iter()
            .map(|bar| (bar.cut, bar.parts.iter().map(|part| part.height).collect()))
            .collect();
        assert_eq!(drawn, [(true, vec![25.0, 75.0]), (false, vec![25.0])]);
    }

    #[test]
    fn nothing_says_so() {
        for page in [
            look(Period::Month, "/h/old"),
            Insight::of(&[], &Look::default(), &slots()),
        ] {
            assert!(page.charts.is_empty() && page.tables.is_empty());
            assert_eq!(page.empty, "No turn ended in this period");
        }
    }
}
