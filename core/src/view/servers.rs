//! The servers of a project, as the page shows them.

use serde::Serialize;

use crate::servers::{Recipe, Server};
use crate::view::standing::Tone;

/// Where a server stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Run {
    /// It was not started, or the user stopped it.
    #[default]
    Off,
    /// It runs, and answers at this address, "" while nobody knows it.
    On(String),
    /// It was asked to end.
    Ending,
    /// It ended by itself, with this exit code.
    Over(u32),
}

/// What can be done with a server now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Press {
    /// Start it.
    Start,
    /// Stop it.
    Stop,
    /// Wait: it ends.
    Wait,
}

/// A server as the page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServerView {
    /// Which one, and how it starts.
    #[serde(flatten)]
    pub server: Server,
    /// What its button does.
    pub press: Press,
    /// Where it stands, in words. "" when it is off.
    pub note: String,
    /// How its state looks.
    pub tone: Tone,
    /// Where it answers, "" when nobody knows it.
    pub address: String,
    /// How many times it was started: another number is another output. 0 when there is nothing to read.
    pub round: u64,
}

/// All of a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServersView {
    /// One by one.
    pub list: Vec<ServerView>,
    /// How they look together: what went wrong first.
    pub tone: Tone,
}

/// What its folder can start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Offers {
    /// One by one.
    pub offers: Vec<Recipe>,
}

impl ServerView {
    /// How a server shows.
    pub fn of(server: &Server, run: Run, round: u64) -> Self {
        let (press, tone, note) = match &run {
            Run::Off => (Press::Start, Tone::Calm, String::new()),
            Run::On(_) => (Press::Stop, Tone::Running, "Running".into()),
            Run::Ending => (Press::Wait, Tone::Calm, "Stopping".into()),
            Run::Over(0) => (Press::Start, Tone::Calm, "Ended by itself".into()),
            Run::Over(code) => (Press::Start, Tone::Bad, format!("Failed, exit code {code}")),
        };
        let address = match run {
            Run::On(address) => address,
            _ => String::new(),
        };
        Self {
            server: server.clone(),
            press,
            note,
            tone,
            address,
            round,
        }
    }
}

impl ServersView {
    /// How these show together.
    pub fn of(list: Vec<ServerView>) -> Self {
        let any = |tone| list.iter().any(|one| one.tone == tone).then_some(tone);
        let tone = any(Tone::Bad).or_else(|| any(Tone::Running));
        Self {
            tone: tone.unwrap_or(Tone::Calm),
            list,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_seen_over_what_runs_and_an_address_only_while_it_runs() {
        let server = Server {
            id: 1,
            recipe: Recipe::default(),
        };
        let view = |run| ServerView::of(&server, run, 1);
        let on = view(Run::On("http://localhost:1".into()));
        assert_eq!(
            (on.press, on.address.as_str()),
            (Press::Stop, "http://localhost:1")
        );
        let failed = view(Run::Over(2));
        assert_eq!(
            (failed.note.as_str(), failed.press),
            ("Failed, exit code 2", Press::Start)
        );
        let tone = |list| ServersView::of(list).tone;
        assert_eq!(tone(vec![on.clone(), failed]), Tone::Bad);
        assert_eq!(tone(vec![on, view(Run::Off)]), Tone::Running);
        assert_eq!(tone(vec![view(Run::Ending)]), Tone::Calm);
    }
}
