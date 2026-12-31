//! What the user reads when they come back: the result, its proof, what was decided without them.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::plan::{Choice, TaskStatus, read_options, read_path, read_picture};
use crate::reply;

/// Choices left on the page after the last reading of a work.
const MAX_CHOICES: usize = 3;

/// How a mission ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Finished and proved.
    #[default]
    Done,
    /// Waits for the user.
    Blocked,
    /// Not proved.
    OffTrack,
    /// The user stopped it.
    Stopped,
}

/// The page the user comes back to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Report {
    /// How it ended.
    pub outcome: Outcome,
    /// What was done, one line per task.
    pub summary: String,
    /// What it needs from the user, when blocked.
    pub question: String,
    /// Ready answers, when a single question is asked.
    pub options: Vec<Choice>,
    /// A picture that compares them, "" without one.
    pub picture: String,
    /// Whether the proof passed.
    pub proof_ok: bool,
    /// What the proof said, or what went wrong.
    pub evidence: String,
    /// Choices made without the user.
    pub choices: Vec<String>,
    /// What nobody saw work.
    pub unchecked: Vec<String>,
    /// What the user no longer has; `None` when it could not be told.
    pub removed: Option<Vec<String>>,
    /// Tasks added and dropped on the way.
    pub list_changes: Vec<String>,
    /// Start of the work, 0 before it.
    pub started: f64,
    /// End of the work, 0 before it.
    pub ended: f64,
}

impl Default for Report {
    fn default() -> Self {
        Self {
            outcome: Outcome::Done,
            summary: String::new(),
            question: String::new(),
            options: Vec::new(),
            picture: String::new(),
            proof_ok: false,
            evidence: String::new(),
            choices: Vec::new(),
            unchecked: Vec::new(),
            removed: Some(Vec::new()),
            list_changes: Vec::new(),
            started: 0.0,
            ended: 0.0,
        }
    }
}

impl Report {
    /// The report of a mission that starts, or goes on after a question: notes and start time are kept.
    pub fn begin(previous: Option<&Self>, now: f64) -> Self {
        let kept = previous.cloned().unwrap_or_default();
        Self {
            choices: kept.choices,
            unchecked: kept.unchecked,
            list_changes: kept.list_changes,
            started: if kept.started > 0.0 {
                kept.started
            } else {
                now
            },
            ..Self::default()
        }
    }

    /// Adds what the agent noted, without repeats.
    pub fn note(&mut self, notes: &Notes) {
        for (list, added) in [
            (&mut self.choices, &notes.choices),
            (&mut self.unchecked, &notes.unchecked),
        ] {
            for text in added {
                if !list.contains(text) {
                    list.push(text.clone());
                }
            }
        }
    }

    /// Keeps the notes that a last reader finds worth it.
    pub fn close(&mut self, closing: &Closing) {
        let unchecked = std::mem::take(&mut self.unchecked);
        self.unchecked = Some(closing.missing.clone())
            .filter(|text| !text.is_empty())
            .into_iter()
            .collect();
        self.unchecked.extend(
            numbered(unchecked)
                .filter(|(n, _)| !closing.settled.contains(n))
                .map(|(_, text)| text),
        );
        let choices = std::mem::take(&mut self.choices);
        let mut kept: Vec<i64> = Vec::new();
        for n in &closing.choices {
            if *n >= 1 && usize::try_from(*n).is_ok_and(|n| n <= choices.len()) && !kept.contains(n)
            {
                kept.push(*n);
            }
        }
        kept.truncate(MAX_CHOICES);
        self.choices = kept
            .iter()
            .filter_map(|n| choices.get(usize::try_from(n - 1).ok()?).cloned())
            .collect();
    }
}

/// Texts with their number, from 1.
fn numbered(texts: Vec<String>) -> impl Iterator<Item = (i64, String)> {
    (1..).zip(texts)
}

/// What the agent wants the user to know on return.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Notes {
    /// Choices the user could have wanted otherwise.
    pub choices: Vec<String>,
    /// What it did not see work.
    pub unchecked: Vec<String>,
}

impl Notes {
    /// Reads the notes of a task's reply.
    pub fn read(raw: &Map<String, Value>) -> Self {
        Self {
            choices: reply::texts(raw, "choices"),
            unchecked: reply::texts(raw, "unchecked"),
        }
    }
}

/// What the last reader of a work in several tasks says of its notes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Closing {
    /// What the goal promised and the work does not give.
    pub missing: String,
    /// Numbers of the unchecked points that no longer hold.
    pub settled: Vec<i64>,
    /// Numbers of the choices to keep, the most important first.
    pub choices: Vec<i64>,
}

impl Closing {
    /// Reads the answer. `None` when a list is missing: a note too many beats a warning lost.
    pub fn read(raw: &Map<String, Value>) -> Option<Self> {
        let numbers = |key: &str| {
            Some(
                raw.get(key)?
                    .as_array()?
                    .iter()
                    .filter_map(Value::as_i64)
                    .collect(),
            )
        };
        Some(Self {
            missing: reply::text(raw, "missing").trim().to_owned(),
            settled: numbers("settled")?,
            choices: numbers("choices")?,
        })
    }
}

/// How one piece of work ended.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemResult {
    /// Done, blocked, failed, or stopped by the user.
    pub status: ItemStatus,
    /// The result in one sentence.
    pub summary: String,
    /// What it needs from the user, when blocked.
    pub question: String,
    /// What proved it, or what went wrong.
    pub evidence: String,
    /// Ready answers to the question.
    pub options: Vec<Choice>,
    /// A picture that compares them, "" without one.
    pub picture: String,
    /// The file that shows it best, as a path in the folder; "" without one.
    pub shows: String,
    /// The parts that are refused, by a step that looks at several.
    pub parts: Vec<String>,
}

/// The ways one piece of work can end.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemStatus {
    /// Proved.
    Done,
    /// Waits for the user.
    Blocked,
    /// Not proved after every attempt.
    #[default]
    Failed,
    /// The user stopped it.
    Stopped,
    /// Sent back to an earlier step of its workflow.
    Refused,
}

impl ItemStatus {
    /// The status its task takes.
    pub fn of_task(self) -> TaskStatus {
        match self {
            Self::Done => TaskStatus::Done,
            Self::Blocked => TaskStatus::Blocked,
            Self::Failed => TaskStatus::Failed,
            Self::Stopped | Self::Refused => TaskStatus::Todo,
        }
    }
}

impl ItemResult {
    /// The agent says it cannot go on alone.
    pub fn blocked(raw: &Map<String, Value>) -> Self {
        Self {
            status: ItemStatus::Blocked,
            summary: reply::text(raw, "summary"),
            question: reply::text(raw, "question"),
            options: read_options(raw),
            picture: read_picture(raw),
            ..Self::default()
        }
    }

    /// The work holds, with what shows it.
    pub fn done(raw: &Map<String, Value>, evidence: String) -> Self {
        Self {
            status: ItemStatus::Done,
            summary: reply::text(raw, "summary"),
            shows: read_path(raw, "shows"),
            evidence,
            ..Self::default()
        }
    }

    /// What it was given does not hold: it goes back, with the reason.
    pub fn refused(raw: &Map<String, Value>) -> Self {
        Self {
            status: ItemStatus::Refused,
            summary: reply::text(raw, "summary"),
            parts: reply::texts(raw, "parts"),
            ..Self::default()
        }
    }

    /// Every attempt failed; `evidence` is what the last one said.
    pub fn failed(evidence: &str) -> Self {
        Self {
            evidence: evidence.trim().to_owned(),
            ..Self::default()
        }
    }

    /// The user stopped the work.
    pub fn stopped() -> Self {
        Self {
            status: ItemStatus::Stopped,
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn closing(value: Value) -> Option<Closing> {
        Closing::read(value.as_object().unwrap())
    }

    fn noted() -> Report {
        let mut report = Report::default();
        let texts = |all: &[&str]| all.iter().map(|text| (*text).to_owned()).collect();
        report.note(&Notes {
            choices: texts(&["c1", "c2", "c3", "c4", "c1"]),
            unchecked: texts(&["never opened", "no key", "slow"]),
        });
        report
    }

    #[test]
    fn notes_do_not_repeat() {
        assert_eq!(noted().choices, ["c1", "c2", "c3", "c4"]);
    }

    #[test]
    fn the_last_reading_drops_what_was_settled_and_says_what_is_missing() {
        let mut report = noted();
        let said = json!({"missing": " the tools ", "settled": [1, 9, "2"], "choices": [4, 1, 4, 0, 7, 2, 3, -1]});
        report.close(&closing(said).unwrap());
        assert_eq!(report.unchecked, ["the tools", "no key", "slow"]);
        assert_eq!(report.choices, ["c4", "c1", "c2"]);
    }

    #[test]
    fn a_bad_last_reading_is_refused() {
        for bad in [
            json!({"settled": 3, "choices": []}),
            json!({"settled": [1]}),
            json!({"settled": [], "choices": null}),
        ] {
            assert_eq!(closing(bad), None);
        }
    }

    #[test]
    fn a_mission_that_goes_on_keeps_its_notes_and_its_start() {
        let mut first = Report {
            started: 5.0,
            question: "which?".into(),
            options: vec![Choice::default()],
            ..noted()
        };
        first.removed = None;
        let next = Report::begin(Some(&first), 9.0);
        assert_eq!(
            (
                next.started,
                next.question.as_str(),
                next.options.len(),
                next.choices.len()
            ),
            (5.0, "", 0, 4)
        );
        assert_eq!(next.removed, Some(vec![]));
        assert_eq!(Report::begin(None, 9.0).started, 9.0);
    }

    #[test]
    fn a_saved_report_tells_unknown_from_nothing() {
        let removed = |value: Value| serde_json::from_value::<Report>(value).unwrap().removed;
        assert_eq!(removed(json!({"removed": null})), None);
        assert_eq!(removed(json!({})), Some(vec![]));
    }

    #[test]
    fn a_blocked_reply_keeps_its_question_and_options() {
        let raw =
            json!({"question": "which?", "options": ["a", ""], "picture": "/work/.fennec/a.png"});
        let result = ItemResult::blocked(raw.as_object().unwrap());
        assert_eq!(
            (result.status.of_task(), result.question.as_str()),
            (TaskStatus::Blocked, "which?")
        );
        assert_eq!(
            (result.options[0].label.as_str(), result.picture.as_str()),
            ("a", ".fennec/a.png")
        );
    }
}
