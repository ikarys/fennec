//! Undoing a file edit made in place: what the log says about one tool call.
use crate::domain::event::Event;
use serde::{Deserialize, Serialize};

/// What a write/edit result records so the human can undo it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Undo {
    /// `snapshot` is the snapshot id (a fennec id), `path` the absolute file path, `existed` false when the edit created the file.
    #[serde(rename_all = "camelCase")]
    Available {
        snapshot: String,
        path: String,
        existed: bool,
    },
    /// The file was over the size limit: no copy was taken.
    TooLarge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoRefusal {
    NoCall,
    NoSnapshot,
    AlreadyUndone,
}

/// The snapshot to restore for `call_id`, or why it cannot be undone: no such
/// call in this session, no snapshot taken (or the file was too large), or
/// already undone.
pub fn undoable(events: &[Event], call_id: &str) -> Result<Undo, UndoRefusal> {
    let result = events.iter().find_map(|event| match event {
        Event::ToolResult {
            tool_call_id,
            result,
            ..
        } if tool_call_id == call_id => Some(result),
        _ => None,
    });
    let Some(result) = result else {
        return Err(UndoRefusal::NoCall);
    };
    let undone = events
        .iter()
        .any(|event| matches!(event, Event::ToolUndone { call_id: done, .. } if done == call_id));
    if undone {
        return Err(UndoRefusal::AlreadyUndone);
    }
    match &result.undo {
        None | Some(Undo::TooLarge) => Err(UndoRefusal::NoSnapshot),
        Some(undo) => Ok(undo.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::event::{Event, ToolResult};

    fn result_event(call_id: &str, undo: Option<Undo>) -> Event {
        let mut result = ToolResult::success("done".to_string(), false);
        result.undo = undo;
        Event::ToolResult {
            message_id: "m1".to_string(),
            tool_call_id: call_id.to_string(),
            result,
        }
    }

    fn available() -> Undo {
        Undo::Available {
            snapshot: "snap-1".to_string(),
            path: "/tmp/a.txt".to_string(),
            existed: true,
        }
    }

    #[test]
    fn refuses_without_a_snapshot() {
        let events = vec![
            result_event("c1", None),
            result_event("c2", Some(Undo::TooLarge)),
        ];
        assert_eq!(undoable(&events, "c1"), Err(UndoRefusal::NoSnapshot));
        assert_eq!(undoable(&events, "c2"), Err(UndoRefusal::NoSnapshot));
        assert_eq!(undoable(&events, "missing"), Err(UndoRefusal::NoCall));
    }

    #[test]
    fn refuses_twice() {
        let events = vec![
            result_event("c1", Some(available())),
            Event::ToolUndone {
                call_id: "c1".to_string(),
                path: "/tmp/a.txt".to_string(),
            },
        ];
        assert_eq!(undoable(&events, "c1"), Err(UndoRefusal::AlreadyUndone));
    }

    #[test]
    fn finds_the_snapshot_of_the_call() {
        let undo = available();
        let events = vec![result_event("c1", Some(undo.clone()))];
        assert_eq!(undoable(&events, "c1"), Ok(undo));
    }
}
