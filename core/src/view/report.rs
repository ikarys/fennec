//! The page the user comes back to, in the words they read.

use serde::Serialize;

use crate::plan::{Choice, Frame};
use crate::report::{Outcome, Report};
use crate::text::plural;

/// A report, ready to be shown.
#[derive(Debug, PartialEq, Serialize)]
pub struct ReportView<'a> {
    /// The result, or the question.
    pub heading: &'a str,
    /// Ready answers to the question.
    pub options: &'a [Choice],
    /// A picture that compares them, "" without one.
    pub picture: &'a str,
    /// What was done, one line per task.
    pub done: Vec<&'a str>,
    /// What proves it, and what nobody checked.
    pub proof: Vec<Proof<'a>>,
    /// Heading of the raw proof.
    pub evidence_label: &'static str,
    /// The raw proof, or what went wrong.
    pub evidence: &'a str,
    /// The work is not proved: what went wrong is worth reading at once.
    pub went_wrong: bool,
    /// What the user no longer has; `None` when it could not be told.
    pub removed: Option<&'a [String]>,
    /// Heading of the choices.
    pub choices_label: String,
    /// Choices made without the user.
    pub choices: &'a [String],
    /// Tasks added and dropped on the way.
    pub list_changes: &'a [String],
}

/// One line of proof.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Proof<'a> {
    /// How far to trust it.
    pub trust: Trust,
    /// The same, in words.
    pub label: &'static str,
    /// What is proved, or not.
    pub text: &'a str,
    /// The command that proved it, "" when none did.
    pub command: &'a str,
}

/// What Fennec ran itself is told apart from what a model only says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Trust {
    /// Fennec ran a command.
    Verified,
    /// A model said so.
    Judged,
    /// It failed.
    Failed,
}

impl<'a> ReportView<'a> {
    /// The page of a report and the plan it answers.
    pub fn of(report: &'a Report, frame: &'a Frame) -> Self {
        let blocked = report.outcome == Outcome::Blocked;
        let went_wrong = report.outcome == Outcome::OffTrack;
        Self {
            heading: match report.outcome {
                Outcome::Done => "It is finished",
                Outcome::Blocked if report.question.is_empty() => "I need you",
                Outcome::Blocked => &report.question,
                Outcome::OffTrack => "I stopped, it was going off track",
                Outcome::Stopped => "Stopped",
            },
            options: &report.options,
            picture: &report.picture,
            done: report
                .summary
                .lines()
                .filter(|line| !line.is_empty())
                .collect(),
            proof: if blocked {
                Vec::new()
            } else {
                proof(report, frame)
            },
            evidence_label: if went_wrong {
                "What went wrong"
            } else {
                "Evidence"
            },
            evidence: if blocked { "" } else { &report.evidence },
            went_wrong,
            removed: report.removed.as_deref(),
            choices_label: plural(report.choices.len(), "choice") + " I made without you",
            choices: &report.choices,
            list_changes: &report.list_changes,
        }
    }
}

/// The lines of proof: the whole work first, then what nobody checked.
fn proof<'a>(report: &'a Report, frame: &'a Frame) -> Vec<Proof<'a>> {
    let (trust, label, command) = match (report.proof_ok, frame.check.is_empty()) {
        (false, _) => (Trust::Failed, "Not proved", ""),
        (true, false) => (Trust::Verified, "Verified by Fennec", frame.check.as_str()),
        (true, true) => (Trust::Judged, "Judged by the model", ""),
    };
    let unchecked = report.unchecked.iter().map(|text| Proof {
        trust: Trust::Judged,
        label: "Not checked",
        text,
        command: "",
    });
    std::iter::once(Proof {
        trust,
        label,
        text: &frame.proof,
        command,
    })
    .chain(unchecked)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(check: &str) -> Frame {
        Frame {
            proof: "it works".into(),
            check: check.into(),
            ..Frame::default()
        }
    }

    #[test]
    fn a_command_is_told_apart_from_an_opinion() {
        let report = Report {
            proof_ok: true,
            unchecked: vec!["the print".into()],
            ..Report::default()
        };
        let (run, judged) = (frame("make test"), frame(""));
        let lines = ReportView::of(&report, &run).proof;
        assert_eq!(
            (lines[0].trust, lines[0].command),
            (Trust::Verified, "make test")
        );
        assert_eq!(
            (lines[1].label, lines[1].text),
            ("Not checked", "the print")
        );
        assert_eq!(
            ReportView::of(&report, &judged).proof[0].trust,
            Trust::Judged
        );
        assert_eq!(
            ReportView::of(&Report::default(), &run).proof[0].label,
            "Not proved"
        );
    }

    #[test]
    fn a_question_is_the_heading_and_proves_nothing() {
        let mut report = Report {
            outcome: Outcome::Blocked,
            question: "which?".into(),
            evidence: "x".into(),
            ..Report::default()
        };
        let plan = frame("");
        let view = ReportView::of(&report, &plan);
        assert_eq!(
            (view.heading, view.proof.len(), view.evidence),
            ("which?", 0, "")
        );
        report.question.clear();
        assert_eq!(ReportView::of(&report, &plan).heading, "I need you");
    }

    #[test]
    fn what_went_wrong_is_said_first() {
        let report = Report {
            outcome: Outcome::OffTrack,
            evidence: "boom".into(),
            summary: "a\n\nb".into(),
            removed: None,
            choices: vec!["c".into()],
            ..Report::default()
        };
        let plan = frame("");
        let view = ReportView::of(&report, &plan);
        assert!(view.went_wrong && view.removed.is_none());
        assert_eq!(
            (view.evidence_label, view.done, view.choices_label.as_str()),
            (
                "What went wrong",
                vec!["a", "b"],
                "1 choice I made without you"
            )
        );
    }
}
