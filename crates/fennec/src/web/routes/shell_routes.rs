//! A message starting with `!`: the human runs that command themselves, on
//! the host, in the session's folder, and its report joins the conversation
//! for the model's next turn. The human's action (trust zone 1): no model
//! turn, no sandbox, no approval.

use crate::agent::ports::EventLog;
use crate::domain::event::Event;
use crate::domain::open_calls::open_calls;
use crate::tools::run_command::run_for_human;
use crate::web::App;
use crate::web::http::{HttpError, error, send_json};
use crate::web::routes::session_routes::append_human_event;
use serde_json::json;
use std::net::TcpStream;

/// Runs `command` and records it as `shell.ran`. Refused while a turn runs
/// (checked before and after the run) or a tool call is still open (a
/// question waiting for its answer): the event must not land between a
/// model's tool call and its result.
// ponytail: runs inside the request (default 120 s timeout, no streamed
// output, no stop button); move to a background task if long commands matter.
pub(crate) fn run(
    app: &App,
    stream: &mut TcpStream,
    id: &str,
    command: &str,
) -> Result<(), HttpError> {
    if command.is_empty() {
        return error(stream, 400, "no command after !");
    }
    let store = app.store()?;
    let (session, project) = app.require_session(id)?;
    if app.turns.is_running(id) {
        return error(stream, 409, "a turn is running");
    }
    if !open_calls(&store.events(id)?).is_empty() {
        return error(stream, 409, "a tool call waits for its answer: reply first");
    }
    let place = app.place(&store, &session, &project)?;
    let result = run_for_human(command, &place.workdir);
    if app.turns.is_running(id) {
        return error(stream, 409, "a turn started while the command ran");
    }
    let output = result.output.or(result.error).unwrap_or_default();
    let event = Event::ShellRan {
        command: command.to_string(),
        output,
        truncated: result.truncated,
    };
    append_human_event(app, &store, id, Some(event))?;
    send_json(stream, 202, &json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::id::new_id;
    use crate::web::test_support::{app, response};

    fn setup() -> (std::path::PathBuf, App, String) {
        let base = std::env::temp_dir().join(format!("fennec-shell-{}", new_id()));
        let workdir = base.join("work");
        std::fs::create_dir_all(&workdir).unwrap();
        let app = app(base.join("fennec.db"));
        let store = app.store().unwrap();
        let project = store.chat_project(&workdir.display().to_string()).unwrap();
        let sid = store.create_session(&project, "t").unwrap();
        (base, app, sid)
    }

    #[test]
    fn a_command_runs_and_is_recorded() {
        let (base, app, sid) = setup();
        let reply = response(|stream| run(&app, stream, &sid, "echo hi").unwrap());
        assert!(reply.starts_with("HTTP/1.1 202"), "{reply}");
        let events = app.store().unwrap().events(&sid).unwrap();
        assert!(events.iter().any(|event| matches!(
            event,
            Event::ShellRan { command, output, .. }
                if command == "echo hi" && output.contains("hi")
        )));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_running_turn_is_409_and_runs_nothing() {
        let (base, app, sid) = setup();
        app.turns.mark_running_for_test(&sid);
        let reply = response(|stream| run(&app, stream, &sid, "echo hi").unwrap());
        assert!(reply.starts_with("HTTP/1.1 409"), "{reply}");
        let events = app.store().unwrap().events(&sid).unwrap();
        assert!(!events.iter().any(|e| matches!(e, Event::ShellRan { .. })));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn an_open_tool_call_is_409() {
        let (base, app, sid) = setup();
        let call = crate::domain::event::ToolCall {
            id: "c1".into(),
            name: "ask_user".into(),
            arguments: serde_json::json!({}),
            parse_error: None,
            raw_arguments: None,
        };
        app.store()
            .unwrap()
            .append(
                &sid,
                &Event::ToolCall {
                    message_id: "m1".into(),
                    tool_call: call,
                },
            )
            .unwrap();
        let reply = response(|stream| run(&app, stream, &sid, "echo hi").unwrap());
        assert!(reply.starts_with("HTTP/1.1 409"), "{reply}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn an_empty_command_is_400() {
        let (base, app, sid) = setup();
        let reply = response(|stream| run(&app, stream, &sid, "").unwrap());
        assert!(reply.starts_with("HTTP/1.1 400"), "{reply}");
        let _ = std::fs::remove_dir_all(&base);
    }
}
