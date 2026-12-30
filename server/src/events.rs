//! Tells the open pages that something changed.

use fennec_core::conversation::{Conversation, Phase};
use fennec_core::view::steps::Doings;
use serde::Serialize;
use tokio::sync::broadcast;

/// Events a slow page can be late by. One that misses some reloads everything anyway.
const BACKLOG: usize = 256;

/// Something changed: a conversation, or how they are arranged.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Event {
    /// Which conversation, absent for the arrangement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Set when it now calls the user back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call: Option<Call>,
    /// What its agent does now. Nothing else changed then: there is nothing to read again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live: Option<Doings>,
}

/// What to tell a user who left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Call {
    /// Why and what: "Finished: the site".
    pub title: String,
    /// The same, as a sentence.
    pub body: &'static str,
}

impl Call {
    /// A call when a work that was under way ended by itself.
    fn of(before: Phase, c: &Conversation) -> Option<Self> {
        let (label, body) = match c.phase {
            // An agent that woke up and found nothing to do calls nobody.
            _ if !before.under_way() || c.quiet() => return None,
            Phase::Done => ("Finished", "It is finished."),
            Phase::Blocked => ("Needs you", "It needs you."),
            Phase::OffTrack => ("Off track", "It stopped, off track."),
            _ => return None,
        };
        Some(Self {
            title: format!("{label}: {}", c.title),
            body,
        })
    }
}

/// Sends events to every open page.
#[derive(Debug, Clone)]
pub struct Events(broadcast::Sender<Event>);

impl Default for Events {
    fn default() -> Self {
        Self(broadcast::channel(BACKLOG).0)
    }
}

impl Events {
    /// Tells that a conversation changed. `before` is the phase it was in.
    pub fn publish(&self, before: Phase, c: &Conversation) {
        // An error only means that no page is open.
        let _ = self.0.send(Event {
            id: Some(c.id.clone()),
            call: Call::of(before, c),
            live: None,
        });
    }

    /// Calls the user: the agent of a conversation waits for their word to go on.
    pub fn wants(&self, id: &str, title: &str) {
        let _ = self.0.send(Event {
            id: Some(id.into()),
            call: Some(Call {
                title: format!("Needs you: {title}"),
                body: "It asks to run a command on your machine.",
            }),
            live: None,
        });
    }

    /// Tells that something around a conversation changed, not the conversation itself.
    pub fn touched(&self, id: &str) {
        let _ = self.0.send(Event {
            id: Some(id.into()),
            ..Event::default()
        });
    }

    /// Tells what the agent of a conversation does now.
    pub fn live(&self, id: &str, doings: Doings) {
        let _ = self.0.send(Event {
            id: Some(id.into()),
            live: Some(doings),
            ..Event::default()
        });
    }

    /// Whether a page is open.
    pub fn heard(&self) -> bool {
        self.0.receiver_count() > 0
    }

    /// Tells that the sessions are arranged another way.
    pub fn arranged(&self) {
        let _ = self.0.send(Event::default());
    }

    /// What a page listens to.
    pub fn listen(&self) -> broadcast::Receiver<Event> {
        self.0.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_work_that_ends_calls_the_user() {
        let events = Events::default();
        let mut listener = events.listen();
        let mut said = |before, phase| {
            events.publish(
                before,
                &Conversation {
                    title: "site".into(),
                    phase,
                    ..Conversation::default()
                },
            );
            listener.try_recv().unwrap().call.map(|call| call.title)
        };
        assert_eq!(said(Phase::Working, Phase::Done).unwrap(), "Finished: site");
        assert_eq!(
            said(Phase::Queued, Phase::Blocked).unwrap(),
            "Needs you: site"
        );
        assert!(
            said(Phase::Working, Phase::Chat).is_none() && said(Phase::Done, Phase::Done).is_none()
        );
    }
}
