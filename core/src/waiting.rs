//! What the user says while the agent works: it waits, is read between two steps or answered next, or goes back to
//! the line. For a work left alone it is a note, read between two steps too, or with the next task.

use serde::{Deserialize, Serialize};

use crate::command::{Piece, Words};
use crate::conversation::{Conversation, Heard, Message, Phase, Refused, Role};
use crate::handed;
use crate::prompts::{self, fill};
use crate::step::Step;

/// A message that waits to be read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Waiting {
    /// What it says.
    pub text: String,
    /// What the model gets in its place, when it calls a command. Empty when it gets the same.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prompt: Vec<Piece>,
    /// When it was said, in Unix seconds. It names it.
    pub at: f64,
    /// The user does not want to wait: what runs is being stopped for it. Forgotten by a restart, which stops all.
    #[serde(skip)]
    pub now: bool,
}

/// A message that came too late to be read by the turn that ran: it is the next request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Late {
    /// What it says, as the model gets it.
    pub text: String,
    /// A plan waits for approval, so nothing may be built.
    pub planned: bool,
}

impl Conversation {
    /// The user takes back a message nobody has read.
    pub fn take_back(&mut self, said_at: f64) -> Result<(), Refused> {
        let at = self.place_of(said_at)?;
        self.waiting.remove(at);
        Ok(())
    }

    /// The user wants a message that waits to be read at once. What runs has to be stopped for it.
    pub fn hurry(&mut self, said_at: f64) -> Result<(), Refused> {
        let at = self.place_of(said_at)?;
        if !self.can_hurry() {
            return Err(Refused("this message cannot be sent now"));
        }
        self.waiting[at].now = true;
        Ok(())
    }

    /// Whether what runs can be stopped for a message: an answer, or a plan that is being written.
    pub fn can_hurry(&self) -> bool {
        self.busy && !self.phase.under_way()
    }

    /// The user wants the notes left to a work to be read at once. Its step has to be stopped for them.
    pub fn hurry_notes(&mut self) -> Result<(), Refused> {
        if !self.can_hurry_notes() {
            return Err(Refused("there is nothing to send now"));
        }
        self.rush = true;
        Ok(())
    }

    /// Whether the step of a work can be stopped for its notes.
    pub fn can_hurry_notes(&self) -> bool {
        self.busy && self.phase == Phase::Working && !self.rush && !self.unread_notes().is_empty()
    }

    /// The step was stopped for the notes: it starts again with them. False when it was stopped for good.
    pub fn heed_notes(&mut self) -> bool {
        std::mem::take(&mut self.rush)
    }

    /// Whether a message waits for what runs to stop.
    pub fn hurried(&self) -> bool {
        self.waiting.iter().any(|message| message.now)
    }

    /// The user stops all: nothing is sent after it.
    pub fn forget_hurry(&mut self) {
        self.waiting
            .iter_mut()
            .for_each(|message| message.now = false);
        self.rush = false;
    }

    /// What ran has stopped: the messages it was stopped for become a request. The others still wait.
    pub fn hear_hurried(&mut self, now: f64) -> Option<Late> {
        if self.at_rest().is_err() || self.phase == Phase::Framing {
            return None;
        }
        let first = self.take_hurried();
        let others = std::mem::take(&mut self.waiting);
        let late = self.hear_these(&first, now);
        self.waiting = others;
        late
    }

    /// The plan that was being written was stopped for these messages: they go in the log, and it is written again with
    /// them. Gives what the agent is told, `None` when nothing is in a hurry. The others still wait.
    pub fn read_hurried(&mut self, now: f64) -> Option<String> {
        let words = joined(&self.take_hurried())?;
        let told = words.received();
        self.messages.push(Message::heard(words, now));
        Some(told)
    }

    /// Takes the messages what runs was stopped for out of the ones that wait.
    fn take_hurried(&mut self) -> Vec<Waiting> {
        let waiting = std::mem::take(&mut self.waiting);
        let (first, others) = waiting.into_iter().partition(|message| message.now);
        self.waiting = others;
        first
    }

    /// Where a message that waits is, named by its time.
    fn place_of(&self, said_at: f64) -> Result<usize, Refused> {
        let mut waiting = self.waiting.iter();
        waiting
            .position(|message| message.at.total_cmp(&said_at).is_eq())
            .ok_or(Refused("it has already read this message"))
    }

    /// The agent reads what waits, between two steps. What it `did` before goes in the log, above these words. Gives
    /// what it is told, `None` when nothing waits.
    pub fn read_midway(&mut self, did: Vec<Step>, now: f64) -> Option<String> {
        let waiting = std::mem::take(&mut self.waiting);
        let told = joined(&waiting)?.received();
        if !did.is_empty() {
            self.say(Role::Agent, "", now);
            if let Some(message) = self.messages.last_mut() {
                message.steps = did;
            }
        }
        for Waiting {
            text, prompt, at, ..
        } in waiting
        {
            self.messages.push(Message {
                midway: true,
                ..Message::heard(Words { text, prompt }, at)
            });
        }
        Some(fill(prompts::MIDWAY, &[("text", &told)]))
    }

    /// All the notes go with a task that starts. Gives them, one per line.
    pub fn tell_notes(&mut self) -> String {
        self.told = self.notes.len();
        self.notes.join("\n")
    }

    /// The notes the turn that runs was not given.
    pub fn unread_notes(&self) -> &[String] {
        self.notes.get(self.told..).unwrap_or_default()
    }

    /// The agent reads the notes left since its task started. Gives what it is told, `None` when there is nothing new.
    pub fn read_notes(&mut self) -> Option<String> {
        let unread = self.unread_notes().to_vec();
        for note in &unread {
            let mut said = self.messages.iter_mut().rev();
            // A note is in the log since it was said.
            let said = said
                .find(|said| said.role == Role::User && !said.midway && said.received() == *note);
            said.into_iter().for_each(|said| said.midway = true);
        }
        self.told = self.notes.len();
        (!unread.is_empty()).then(|| fill(prompts::MIDWAY, &[("text", &unread.join("\n\n"))]))
    }

    /// The task was answered: the notes it was given are read. False when there was none.
    pub fn drop_told(&mut self) -> bool {
        let told = std::mem::take(&mut self.told).min(self.notes.len());
        self.notes.drain(..told).count() > 0
    }

    /// What still waits once a turn is over becomes a request, or a note when the work goes on.
    pub fn hear_late(&mut self, now: f64) -> Option<Late> {
        let waiting = std::mem::take(&mut self.waiting);
        self.hear_these(&waiting, now)
    }

    /// Messages that waited become one request, or a note when the work goes on.
    fn hear_these(&mut self, waiting: &[Waiting], now: f64) -> Option<Late> {
        let words = joined(waiting)?;
        let text = words.received();
        match self.hear(words, now) {
            Ok(Heard::Answer { planned }) => Some(Late { text, planned }),
            _ => None,
        }
    }

    /// What nobody read when all stopped. It is offered again in the line, "" when there is nothing.
    pub fn unread(&self) -> String {
        let runs = self.busy || self.phase.under_way() || self.phase == Phase::Framing;
        let waiting = joined(&self.waiting).filter(|_| !runs);
        waiting.unwrap_or_default().text
    }
}

/// Several messages as one.
fn joined(waiting: &[Waiting]) -> Option<Words> {
    let texts: Vec<&str> = waiting.iter().map(|said| said.text.as_str()).collect();
    let mut prompt = Vec::new();
    if waiting.iter().any(|said| !said.prompt.is_empty()) {
        let piece = |text: &str, typed| Piece {
            text: text.into(),
            typed,
        };
        for said in waiting {
            if !prompt.is_empty() {
                prompt.push(piece("\n\n", false));
            }
            if said.prompt.is_empty() {
                prompt.push(piece(&said.text, true));
            }
            prompt.extend(said.prompt.iter().cloned());
        }
    }
    // The files of all go at the end, where they are read apart from the words.
    let (words, files): (Vec<&str>, Vec<_>) = texts.iter().map(|text| handed::split(text)).unzip();
    let words: Vec<&str> = words.into_iter().filter(|text| !text.is_empty()).collect();
    let paths: Vec<&str> = files
        .iter()
        .flatten()
        .map(|file| file.path.as_str())
        .collect();
    let text = handed::join(&words.join("\n\n"), &paths);
    (!texts.is_empty()).then_some(Words { text, prompt })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A conversation that answers "one", with two messages said meanwhile.
    fn working() -> Conversation {
        let mut c = Conversation::new("c".into(), None, 0.0);
        assert_eq!(c.hear("one", 1.0), Ok(Heard::Answer { planned: false }));
        assert_eq!(c.hear("in blue", 2.0), Ok(Heard::Noted));
        assert_eq!(c.hear("and big", 3.0), Ok(Heard::Noted));
        c
    }

    fn texts(c: &Conversation) -> Vec<&str> {
        c.messages.iter().map(|m| m.text.as_str()).collect()
    }

    #[test]
    fn what_is_said_while_it_works_waits_out_of_the_log() {
        let mut c = working();
        assert_eq!((texts(&c), c.waiting.len()), (vec!["one"], 2));
        c.take_back(2.0).unwrap();
        assert!(c.take_back(2.0).is_err());
        assert_eq!(c.waiting[0].text, "and big");
    }

    #[test]
    fn what_is_read_midway_comes_after_what_was_done_before() {
        let mut c = working();
        let did = vec![Step::Said {
            said: "I look".into(),
        }];
        let told = c.read_midway(did.clone(), 4.0).unwrap();
        assert!(told.contains("in blue\n\nand big"), "{told}");
        assert_eq!(texts(&c), ["one", "", "in blue", "and big"]);
        assert_eq!(c.messages[1].steps, did);
        assert!(!c.messages[0].midway && c.messages[2].midway && c.messages[3].midway);
        assert_eq!(c.read_midway(did, 5.0), None);
        assert_eq!(c.messages.len(), 4, "nothing was read: nothing moves");
    }

    #[test]
    fn a_note_is_read_once_and_kept_until_the_task_is_answered() {
        let mut c = working();
        c.phase = Phase::Working;
        c.notes.push("in red".into());
        assert_eq!((c.tell_notes().as_str(), c.read_notes()), ("in red", None));
        c.hear("no tax", 4.0).unwrap();
        assert_eq!(c.unread_notes(), ["no tax"]);
        let told = c.read_notes().unwrap();
        assert!(
            told.contains("no tax") && !told.contains("in red"),
            "{told}"
        );
        assert!(c.messages.last().unwrap().midway);
        assert_eq!((c.read_notes(), c.notes.len()), (None, 2));
        c.hear("too late", 5.0).unwrap();
        assert!(c.drop_told());
        assert_eq!(c.notes, ["too late"]);
        assert!(!c.drop_told());
    }

    #[test]
    fn what_comes_too_late_is_the_next_request() {
        let mut c = working();
        c.rest();
        let late = c.hear_late(4.0).unwrap();
        assert_eq!(
            (late.text.as_str(), late.planned),
            ("in blue\n\nand big", false)
        );
        assert!(c.busy && c.waiting.is_empty() && !c.messages[1].midway);
        assert_eq!(c.hear_late(5.0), None);
    }

    #[test]
    fn a_message_in_a_hurry_goes_first_and_the_others_still_wait() {
        let mut c = working();
        c.hurry(3.0).unwrap();
        assert!(c.hurry(9.0).is_err());
        assert_eq!(c.hear_hurried(4.0), None, "it still runs");
        c.rest();
        let late = c.hear_hurried(4.0).unwrap();
        assert_eq!((late.text.as_str(), c.busy), ("and big", true));
        assert_eq!((texts(&c), c.waiting.len()), (vec!["one", "and big"], 1));
        assert!(!c.hurried());
        // Nothing is in a hurry: what waits stays where it is.
        c.rest();
        assert_eq!((c.hear_hurried(5.0), c.unread()), (None, "in blue".into()));
    }

    #[test]
    fn a_stop_wins_over_a_hurry() {
        let mut c = working();
        c.hurry(2.0).unwrap();
        c.forget_hurry();
        c.rest();
        assert_eq!(c.hear_hurried(4.0), None);
        assert_eq!(c.unread(), "in blue\n\nand big");
        assert!(c.hurry(2.0).is_err(), "nothing runs");
    }

    #[test]
    fn a_plan_that_is_written_reads_what_is_in_a_hurry_and_goes_on() {
        let mut c = working();
        c.phase = Phase::Framing;
        assert_eq!(c.read_hurried(4.0), None);
        c.hurry(3.0).unwrap();
        assert_eq!(c.read_hurried(4.0), Some("and big".into()));
        assert_eq!((texts(&c), c.waiting.len()), (vec!["one", "and big"], 1));
        assert!(c.busy && c.phase == Phase::Framing && !c.hurried());
    }

    #[test]
    fn a_step_is_stopped_once_for_the_notes_nobody_read() {
        let mut c = working();
        c.phase = Phase::Working;
        assert!(c.hurry_notes().is_err(), "nothing was noted");
        c.hear("no tax", 4.0).unwrap();
        c.hurry_notes().unwrap();
        assert!(c.hurry_notes().is_err(), "it is being stopped already");
        assert!(c.heed_notes() && !c.heed_notes());
        assert_eq!(c.tell_notes(), "no tax");
        assert!(c.hurry_notes().is_err(), "it is read");
        // The user stops all meanwhile.
        c.hear("no shop", 5.0).unwrap();
        c.hurry_notes().unwrap();
        c.forget_hurry();
        assert!(!c.heed_notes());
        c.phase = Phase::Queued;
        assert!(c.hurry_notes().is_err(), "nothing runs");
    }

    #[test]
    fn several_messages_read_at_once_name_their_files_together() {
        let said = |text: &str| Waiting {
            text: text.into(),
            ..Waiting::default()
        };
        let waiting = [".fennec/a.png", "in blue\n\n.fennec/b.md", "and big"].map(said);
        let text = joined(&waiting).unwrap().text;
        assert_eq!(text, "in blue\n\nand big\n\n.fennec/a.png .fennec/b.md");
    }

    #[test]
    fn what_a_stop_leaves_goes_back_to_the_line() {
        let mut c = working();
        assert_eq!(c.unread(), "");
        c.rest();
        assert_eq!(c.unread(), "in blue\n\nand big");
        c.hear("something else", 5.0).unwrap();
        assert!(c.waiting.is_empty(), "it was offered, and not taken");
    }
}
