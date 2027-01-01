//! A finished work that is corrected: what its report says must still be true of the files, or not be said.

use serde_json::{Map, Value};

use crate::conversation::{Conversation, Phase, Role};
use crate::reply;
use crate::report::{Notes, Outcome};

/// What the page says of a work that changed after its proof, when nobody could check it again.
const NOT_CHECKED: &str = "It was changed after its proof, and not checked again.";
/// What the log says once it was.
const HOLDS: &str = "Checked again after this correction: the proof holds.";
/// The same, when it does not.
const BROKEN: &str = "Checked again after this correction: the proof no longer holds.";

impl Conversation {
    /// It is finished, and its report says that it is proved: whatever changes its files has to prove it again.
    pub fn stands_proved(&self) -> bool {
        self.phase == Phase::Done && self.frame.is_some() && self.report.is_some()
    }

    /// The report says what the work is now, in the words of who corrected it.
    pub fn retell(&mut self, result: &Map<String, Value>) {
        let summary = reply::text(result, "summary");
        let proved = self.stands_proved();
        let Some(report) = self
            .report
            .as_mut()
            .filter(|_| proved && !summary.is_empty())
        else {
            return;
        };
        let Notes { choices, unchecked } = Notes::read(result);
        (report.summary, report.choices, report.unchecked) = (summary, choices, unchecked);
    }

    /// Its files changed: its proof is checked again. Until that ends well, nothing says that it holds.
    pub fn begin_recheck(&mut self) {
        (self.busy, self.rechecking) = (true, true);
        self.activity = "Checking the proof again".into();
    }

    /// How that ended.
    pub fn end_recheck(
        &mut self,
        passed: bool,
        evidence: String,
        removed: Option<Vec<String>>,
        now: f64,
    ) {
        self.rechecking = false;
        self.rest();
        if passed {
            if let Some(report) = &mut self.report {
                (report.proof_ok, report.evidence, report.removed) = (true, evidence, removed);
            }
        } else {
            self.disprove(evidence);
        }
        self.say(Role::System, if passed { HOLDS } else { BROKEN }, now);
    }

    /// Nobody can tell any more whether it holds.
    pub fn leave_unproved(&mut self) {
        self.rechecking = false;
        self.disprove(NOT_CHECKED.into());
    }

    /// The report no longer says that it is proved. What the user says next sends it back to work.
    fn disprove(&mut self, evidence: String) {
        let Some(report) = &mut self.report else {
            return;
        };
        (report.proof_ok, report.outcome) = (false, Outcome::OffTrack);
        report.evidence = evidence;
        self.phase = Phase::OffTrack;
        // Whatever they agreed on, this is another result.
        self.job.iter_mut().for_each(|job| job.agreed = false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Frame;
    use crate::report::Report;
    use serde_json::json;

    /// A finished work, proved.
    fn proved() -> Conversation {
        Conversation {
            phase: Phase::Done,
            frame: Some(Frame::default()),
            report: Some(Report {
                proof_ok: true,
                summary: "a page".into(),
                choices: vec!["blue".into()],
                ..Report::default()
            }),
            ..Conversation::default()
        }
    }

    fn told(c: &mut Conversation, result: &Value) {
        c.retell(result.as_object().unwrap());
    }

    #[test]
    fn a_correction_replaces_what_the_report_said() {
        let mut c = proved();
        told(&mut c, &json!({ "status": "done" }));
        assert_eq!(c.report.as_ref().unwrap().summary, "a page");
        told(
            &mut c,
            &json!({ "summary": "a red page", "unchecked": ["the phone"] }),
        );
        let report = c.report.as_ref().unwrap();
        assert_eq!(report.summary, "a red page");
        assert!(report.choices.is_empty() && report.unchecked == ["the phone"]);
        // Accepted, it is history.
        c.phase = Phase::Chat;
        told(&mut c, &json!({ "summary": "something else" }));
        assert_eq!(c.report.unwrap().summary, "a red page");
    }

    #[test]
    fn what_was_not_checked_to_its_end_is_not_proved() {
        for ends in [
            (|c| c.rest()) as fn(&mut Conversation),
            |c| assert!(c.recover(2.0)),
            |c| c.leave_unproved(),
        ] {
            let mut c = proved();
            c.begin_recheck();
            ends(&mut c);
            let report = c.report.as_ref().unwrap();
            assert!(!report.proof_ok && !c.rechecking);
            assert_eq!(
                (c.phase, report.outcome),
                (Phase::OffTrack, Outcome::OffTrack)
            );
            assert_eq!(report.evidence, NOT_CHECKED);
        }
    }

    #[test]
    fn a_check_says_whether_the_correction_holds() {
        let mut c = proved();
        c.begin_recheck();
        c.end_recheck(true, "$ test".into(), Some(vec!["a".into()]), 2.0);
        let report = c.report.as_ref().unwrap();
        assert!(c.stands_proved() && !c.busy && report.proof_ok);
        assert_eq!(report.removed.as_ref().unwrap(), &["a"]);
        c.begin_recheck();
        c.end_recheck(false, "$ test\nno".into(), None, 3.0);
        assert!(!c.stands_proved() && !c.report.as_ref().unwrap().proof_ok);
        let said: Vec<&str> = c.messages.iter().map(|said| said.text.as_str()).collect();
        assert_eq!(said, [HOLDS, BROKEN]);
    }
}
