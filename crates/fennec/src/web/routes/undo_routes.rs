//! `POST /api/sessions/{id}/undo {callId}`: puts back the file a write or edit changed in place.

use crate::agent::ports::EventLog;
use crate::domain::event::Event;
use crate::domain::undo::Undo;
use crate::domain::undo::{UndoRefusal, undoable};
use crate::snapshot::Snapshots;
use crate::web::App;
use crate::web::http::{HttpError, Request, error, send_json};
use serde_json::json;
use std::net::TcpStream;

pub fn undo(app: &App, req: &Request, stream: &mut TcpStream, id: &str) -> Result<(), HttpError> {
    let body = req.json()?;
    let Some(call_id) = body["callId"].as_str() else {
        return error(stream, 400, "callId is required");
    };
    let call_id = call_id.to_string();
    let store = app.store()?;
    app.require_session(id)?;
    if app.turns.is_running(id) {
        return error(stream, 409, "a turn is running");
    }
    let events = store.events(id)?;
    let undo = match undoable(&events, &call_id) {
        Ok(undo) => undo,
        Err(UndoRefusal::NoCall) => return error(stream, 404, "no such call"),
        Err(UndoRefusal::NoSnapshot) => return error(stream, 409, "this edit has no undo copy"),
        Err(UndoRefusal::AlreadyUndone) => return error(stream, 409, "already undone"),
    };
    let Undo::Available { path, .. } = &undo else {
        return error(stream, 409, "this edit has no undo copy");
    };
    let path = path.clone();
    if let Err(e) = Snapshots::new(&app.settings.db_path, id).restore(&undo) {
        return error(stream, 500, &format!("could not restore {path}: {e}"));
    }
    let event = Event::ToolUndone {
        call_id: call_id.clone(),
        path,
    };
    crate::web::routes::session_routes::append_human_event(app, &store, id, Some(event))?;
    send_json(stream, 202, &json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::ports::EventLog;
    use crate::domain::event::Event;
    use crate::domain::event::ToolResult;
    use crate::domain::id::new_id;
    use crate::web::http::Request;
    use crate::web::test_support::{app, response};

    fn result_event(call_id: &str, undo: crate::domain::undo::Undo) -> Event {
        let mut result = ToolResult::success("done".to_string(), false);
        result.undo = Some(undo);
        Event::ToolResult {
            message_id: "m1".to_string(),
            tool_call_id: call_id.to_string(),
            result,
        }
    }

    fn post(app: &crate::web::App, sid: &str, call_id: &str) -> String {
        let req = Request {
            method: "POST".into(),
            path: format!("/api/sessions/{sid}/undo"),
            query: String::new(),
            headers: Vec::new(),
            body: serde_json::to_vec(&json!({ "callId": call_id })).unwrap(),
        };
        response(|stream| undo(app, &req, stream, sid).unwrap())
    }

    #[test]
    fn undo_restores_and_records() {
        let base = std::env::temp_dir().join(format!("fennec-undo-{}", new_id()));
        let workdir = base.join("work");
        std::fs::create_dir_all(&workdir).unwrap();
        let db = base.join("fennec.db");
        let app = app(db.clone());
        let store = app.store().unwrap();
        let project = store.chat_project(&workdir.display().to_string()).unwrap();
        let sid = store.create_session(&project, "t").unwrap();

        let file = workdir.join("a.txt");
        std::fs::write(&file, "before").unwrap();
        let undo = Snapshots::new(&db, &sid).take(&file).unwrap();
        std::fs::write(&file, "after").unwrap();
        store.append(&sid, &result_event("c1", undo)).unwrap();

        let reply = post(&app, &sid, "c1");
        assert!(reply.starts_with("HTTP/1.1 202"), "{reply}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "before");
        let events = store.events(&sid).unwrap();
        assert!(events.iter().any(|event| matches!(
            event,
            Event::ToolUndone { call_id, .. } if call_id == "c1"
        )));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_call_of_another_session_is_404() {
        let base = std::env::temp_dir().join(format!("fennec-undo-{}", new_id()));
        let workdir = base.join("work");
        std::fs::create_dir_all(&workdir).unwrap();
        let db = base.join("fennec.db");
        let app = app(db.clone());
        let store = app.store().unwrap();
        let project = store.chat_project(&workdir.display().to_string()).unwrap();
        let sid_a = store.create_session(&project, "a").unwrap();
        let sid_b = store.create_session(&project, "b").unwrap();

        let file = workdir.join("a.txt");
        std::fs::write(&file, "before").unwrap();
        let undo = Snapshots::new(&db, &sid_a).take(&file).unwrap();
        std::fs::write(&file, "after").unwrap();
        store.append(&sid_a, &result_event("c1", undo)).unwrap();

        let reply = post(&app, &sid_b, "c1");
        assert!(reply.starts_with("HTTP/1.1 404"), "{reply}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_running_turn_is_409() {
        let base = std::env::temp_dir().join(format!("fennec-undo-{}", new_id()));
        let workdir = base.join("work");
        std::fs::create_dir_all(&workdir).unwrap();
        let db = base.join("fennec.db");
        let app = app(db.clone());
        let store = app.store().unwrap();
        let project = store.chat_project(&workdir.display().to_string()).unwrap();
        let sid = store.create_session(&project, "t").unwrap();

        let file = workdir.join("a.txt");
        std::fs::write(&file, "before").unwrap();
        let undo = Snapshots::new(&db, &sid).take(&file).unwrap();
        std::fs::write(&file, "after").unwrap();
        store.append(&sid, &result_event("c1", undo)).unwrap();
        app.turns.mark_running_for_test(&sid);

        let reply = post(&app, &sid, "c1");
        assert!(reply.starts_with("HTTP/1.1 409"), "{reply}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "after");
        let _ = std::fs::remove_dir_all(&base);
    }
}
