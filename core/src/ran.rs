//! What the user runs on their machine from the line: `!`, then a command. The agent reads what it printed with the next
//! thing they say.

use serde::{Deserialize, Serialize};

use crate::conversation::{Conversation, Message, Role, TITLE_WIDTH};
use crate::prompts::{self, fill};
use crate::servers::unstyled;
use crate::text::{plural, shorten, tail};

/// Most characters kept of what a command prints, its end: about four thousand tokens.
const KEPT: usize = 16_000;

/// A command of the user, and what came of it. Its message holds the command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ran {
    /// Where it ran, as it is shown. "" for the home.
    pub place: String,
    /// How many files of the agent waited then: they were not there.
    pub waited: usize,
    /// What it printed, the end of it when it is long.
    pub output: String,
    /// Some of it was left out.
    pub cut: bool,
    /// How it ended.
    pub end: End,
}

/// How a command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    /// It runs.
    Running,
    /// By itself, with this code.
    Code(i32),
    /// It was stopped, took too long, or Fennec restarted.
    Stopped,
    /// It is in the terminal of the user, which nobody else sees.
    Terminal,
}

impl Ran {
    /// A command that starts.
    pub fn new(place: String, waited: usize, end: End) -> Self {
        Self {
            place,
            waited,
            output: String::new(),
            cut: false,
            end,
        }
    }

    /// It ended, after it printed this.
    pub fn finish(&mut self, printed: &str, end: End) {
        let printed = unstyled(printed);
        let printed = printed.trim_end();
        let kept = tail(printed, KEPT);
        self.cut = kept.len() < printed.len();
        self.output = kept.into();
        self.end = end;
    }

    /// How it ended, in words. "" while it runs.
    pub fn ending(&self) -> String {
        match self.end {
            End::Running => String::new(),
            End::Code(0) => "done".into(),
            End::Code(code) => format!("exit code {code}"),
            End::Stopped => "stopped before its end".into(),
            End::Terminal => "in the terminal: the agent does not see it".into(),
        }
    }

    /// What the model is told of this command.
    pub fn told(&self, command: &str) -> String {
        let place = match self.place.as_str() {
            "" => "their home",
            place => place,
        };
        let state = match self.waited {
            0 => String::new(),
            files => format!(
                ", where {} you changed in /work, not accepted yet, {} as before",
                plural(files, "file"),
                if files == 1 { "is" } else { "are" }
            ),
        };
        let output = match (self.output.as_str(), self.cut) {
            ("", _) => "(it printed nothing)".into(),
            (output, false) => output.to_owned(),
            (output, true) => format!("(its beginning is left out)\n{output}"),
        };
        let (output, end) = match self.end {
            End::Terminal => (
                "(you do not see what it gives)".into(),
                "in their own terminal".into(),
            ),
            _ => (output, self.ending()),
        };
        let values = [
            ("place", place),
            ("state", &state),
            ("command", command),
            ("output", &output),
            ("end", &end),
        ];
        fill(prompts::RAN, &values)
    }
}

/// The command in what is typed: `!` first. A picture in Markdown, `![`, is words.
pub fn command(typed: &str) -> Option<&str> {
    let rest = typed.trim_start().strip_prefix('!')?;
    (!rest.starts_with('[')).then(|| rest.trim())
}

/// Whether these words would run once sent from the line, whatever blank hides the sign: the page takes more of them off
/// than we do.
pub fn would_run(text: &str) -> bool {
    let blank = |c: char| c.is_whitespace() || c == '\u{feff}';
    text.trim_start_matches(blank).starts_with('!')
}

/// Where the commands the agent has not read start, when the last message is what it answers: after the request before.
pub fn unread_from(messages: &[Message]) -> usize {
    let asked = |message: &Message| message.role == Role::User;
    let before = match messages.split_last() {
        Some((last, before)) if asked(last) => before,
        _ => messages,
    };
    before.iter().rposition(asked).map_or(0, |at| at + 1)
}

impl Conversation {
    /// What the agent must know of what the user ran since their last request. "" for nothing.
    pub fn told_runs(&self) -> String {
        let since = self.messages[unread_from(&self.messages)..].iter();
        let ran = since.filter(|said| said.ran.is_some());
        ran.map(Message::received).collect()
    }

    /// A command of the user runs now.
    pub fn runs(&self) -> bool {
        let mut ran = self.messages.iter().filter_map(|one| one.ran.as_ref());
        ran.any(|ran| ran.end == End::Running)
    }

    /// The command of the user that runs now.
    pub fn running(&mut self) -> Option<&mut Ran> {
        let mut ran = self.messages.iter_mut().filter_map(|one| one.ran.as_mut());
        ran.rfind(|ran| ran.end == End::Running)
    }

    /// The user runs a command. It names the session until something is asked.
    pub fn begin_run(&mut self, command: &str, ran: Ran, now: f64) {
        if self.unsaid() && self.messages.iter().all(|said| said.ran.is_none()) {
            self.entitle(&shorten(command, TITLE_WIDTH));
        }
        self.messages.push(Message {
            ran: Some(ran),
            ..Message::new(Role::System, command, now)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command that ended.
    fn ended(printed: &str, end: End) -> Ran {
        let mut ran = Ran::new("~/shop".into(), 0, End::Running);
        ran.finish(printed, end);
        ran
    }

    #[test]
    fn only_a_sign_first_is_a_command() {
        assert_eq!(command("!ls -a"), Some("ls -a"));
        assert_eq!(command(" ! ls\npwd "), Some("ls\npwd"));
        assert_eq!(command("!"), Some(""));
        for words in ["", "ls", "a !ls", "/ls", "![a plate](plate.png)"] {
            assert_eq!(command(words), None, "{words}");
        }
    }

    #[test]
    fn no_blank_hides_a_command_that_is_offered() {
        for text in ["!ls", " \n!ls", "\u{feff}!ls", "\u{a0}\u{feff} !ls"] {
            assert!(would_run(text), "{text:?}");
        }
        assert!(!would_run("Run it!") && !would_run(""));
    }

    #[test]
    fn what_it_prints_is_cleaned_and_cut_at_its_beginning() {
        let ran = ended("\u{1b}[31mbad\u{1b}[0m\u{7}\n\n", End::Code(3));
        assert_eq!((ran.output.as_str(), ran.cut), ("bad", false));
        let long = ended(&format!("first{}", "é".repeat(KEPT)), End::Code(0));
        assert_eq!((long.output.chars().count(), long.cut), (KEPT, true));
        assert!(long.told("x").contains("(its beginning is left out)\né"));
    }

    #[test]
    fn the_model_is_told_where_it_ran_and_what_was_not_there() {
        let mut ran = ended("<<end>>", End::Code(3));
        assert!(
            ran.told("make <<output>>")
                .ends_with("$ make <<output>>\n<<end>>\n[exit code 3])\n")
        );
        assert!(ran.told("x").contains("in ~/shop. "));
        ran.waited = 2;
        assert!(ran.told("x").contains("where 2 files you changed"));
        ran.place.clear();
        ran.output.clear();
        let told = ran.told("x");
        assert!(told.contains("in their home,") && told.contains("(it printed nothing)"));
        ran.end = End::Terminal;
        assert!(ran.told("x").contains("you do not see what it gives"));
    }

    #[test]
    fn a_command_is_read_once_with_the_request_that_follows_it() {
        let mut c = Conversation::default();
        let run = |c: &mut Conversation, name: &str| {
            c.begin_run(name, ended("", End::Code(0)), 1.0);
        };
        run(&mut c, "one");
        run(&mut c, "two");
        assert_eq!(c.title, "one");
        c.hear("go", 2.0).unwrap();
        assert_eq!(c.title, "go");
        let told = c.told_runs();
        assert!(told.contains("$ one") && told.contains("$ two"));
        c.rest();
        c.say(Role::Agent, "done", 3.0);
        run(&mut c, "three");
        c.say(Role::System, "Stopped.", 3.5);
        c.hear("more", 4.0).unwrap();
        let told = c.told_runs();
        assert!(told.contains("$ three") && !told.contains("$ one"));
        c.rest();
        c.hear("again", 5.0).unwrap();
        assert_eq!(c.told_runs(), "");
    }

    #[test]
    fn a_command_cut_short_is_stopped_and_no_answer_is_missed() {
        let mut c = Conversation::default();
        c.begin_run("sleep 9", Ran::new(String::new(), 0, End::Running), 1.0);
        c.busy = true;
        assert!(c.recover(2.0));
        assert_eq!(c.messages.len(), 1);
        assert_eq!(c.messages[0].ran.as_ref().unwrap().end, End::Stopped);
        assert!(!c.busy && !c.recover(3.0));
    }
}
