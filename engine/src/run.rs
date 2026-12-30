//! Runs the engine as a process: a request in a file, reports on its output, what the user says meanwhile on its input.

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::Path;

use serde_json::Value;

use crate::model::local::Local;
use crate::protocol::{Report, Request};
use crate::session::Session;
use crate::tools::Toolbox;
use crate::turn::{Failed, Turn};

/// Folder of the long outputs, in the memory: the model may want to read one again later.
pub(crate) const OUTPUTS: &str = "outputs";

/// Runs the turn asked in this file. Fails only when the request cannot be read: all the rest is reported.
pub fn main(request: &Path, input: &mut dyn BufRead, out: &mut dyn Write) -> io::Result<()> {
    let request: Request = serde_json::from_slice(&fs::read(request)?)?;
    let mut report = |report: Report| {
        // Nobody listens any more: the turn is about to be ended from outside.
        let _ = serde_json::to_string(&report)
            .map_err(io::Error::from)
            .and_then(|line| writeln!(out, "{line}"))
            .and_then(|()| out.flush());
    };
    let ended = turn(&request, &mut report, &mut || answer(input));
    report(match ended {
        Ok(text) => Report::Answer { text },
        Err(failed) => Report::Failed {
            why: failed.to_string(),
        },
    });
    Ok(())
}

/// The answer to the last report, from the next line. A closed or broken input says nothing.
fn answer(input: &mut dyn BufRead) -> Value {
    let mut line = String::new();
    let read = input.read_line(&mut line).ok();
    read.and_then(|_| serde_json::from_str(&line).ok())
        .unwrap_or_default()
}

/// Runs a turn with the real model and the real tools.
fn turn(
    request: &Request,
    report: &mut dyn FnMut(Report),
    answer: &mut dyn FnMut() -> Value,
) -> Result<String, Failed> {
    let mut session = Session::open(
        &request.memory,
        request.session.as_deref(),
        request.session_length,
    )?;
    if let Some(past) = &request.past {
        session.begin_from(past)?;
    }
    report(Report::Session {
        id: session.id().into(),
    });
    let served = &request.model;
    let mut turn = Turn {
        model: &Local::new(served),
        tools: &Toolbox::of(request, &request.memory.join(OUTPUTS)),
        rules: &request.rules,
        context: served.context,
        session: &mut session,
        report,
        answer,
    };
    match &request.prompt {
        Some(prompt) => turn.run(prompt),
        None => turn.compact().map(|()| String::new()),
    }
}

#[cfg(test)]
mod tests {
    use fennec_core::mcp::Lent;
    use serde_json::json;

    use super::*;
    use crate::model::testing::{event, server};
    use crate::protocol::Served;
    use crate::session::entry::Entry;

    /// Runs a request against a server that answers once.
    fn reports(status: &str, body: &str, memory: &Path) -> Vec<Report> {
        told(status, body, memory, Some("hi"))
    }

    /// The same, with this to say.
    fn told(status: &str, body: &str, memory: &Path, prompt: Option<&str>) -> Vec<Report> {
        let (served, _) = server(status, body);
        let request = Request {
            prompt: prompt.map(Into::into),
            rules: "rules".into(),
            model: served,
            painter: None,
            session: None,
            session_length: None,
            past: Some("before".into()),
            shell: true,
            lent: Vec::new(),
            work: memory.into(),
            memory: memory.into(),
        };
        let file = memory.join("request.json");
        fs::write(&file, serde_json::to_vec(&request).unwrap()).unwrap();
        let mut out = Vec::new();
        main(&file, &mut io::empty(), &mut out).unwrap();
        let lines = std::str::from_utf8(&out).unwrap().lines();
        lines
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn a_turn_is_told_from_its_session_to_its_answer() {
        let memory = tempfile::tempdir().unwrap();
        let body = event(&json!({ "content": "hello" }), Some("stop"));
        let told = reports("200 OK", &body, memory.path());
        assert!(matches!(
            told.as_slice(),
            [
                Report::Session { .. },
                Report::Waiting { .. },
                Report::Said { .. },
                Report::Wrote { tokens: 2, .. },
                Report::Spent { .. },
                Report::Answer { text },
            ] if text == "hello"
        ));
    }

    #[test]
    fn a_request_with_nothing_to_say_sums_up() {
        let memory = tempfile::tempdir().unwrap();
        let body = event(&json!({ "content": "hello" }), Some("stop"));
        // It only holds a past, which is a summary already.
        let told = told("200 OK", &body, memory.path(), None);
        assert!(matches!(told.last(), Some(Report::Failed { why }) if why.contains("no summary")));
    }

    #[test]
    fn the_past_is_written_before_the_question() {
        let memory = tempfile::tempdir().unwrap();
        let body = event(&json!({ "content": "hello" }), Some("stop"));
        let told = reports("200 OK", &body, memory.path());
        let Some(Report::Session { id }) = told.first() else {
            panic!("the session comes first: {told:?}");
        };
        let session = Session::open(memory.path(), Some(id), None).unwrap();
        let [Entry::Compacted { text }, Entry::Asked { .. }, ..] = session.entries() else {
            panic!("the past, then the question: {:?}", session.entries());
        };
        assert_eq!(text, "before");
    }

    #[test]
    fn a_line_holds_an_answer_or_nothing() {
        let mut input = "\"in blue\\nand big\"\nnull\nnoise\n".as_bytes();
        let heard = [0; 4].map(|_| answer(&mut input));
        assert_eq!(
            heard,
            [
                json!("in blue\nand big"),
                Value::Null,
                Value::Null,
                Value::Null
            ]
        );
    }

    #[test]
    fn a_turn_that_fails_says_why() {
        let memory = tempfile::tempdir().unwrap();
        let told = reports("401 Unauthorized", "no", memory.path());
        assert!(matches!(told.last(), Some(Report::Failed { why }) if why.contains("401")));
    }

    #[test]
    fn commands_are_only_given_when_allowed_and_lent_tools_as_they_come() {
        let names = |shell| {
            let request = Request {
                prompt: None,
                rules: String::new(),
                model: Served {
                    url: String::new(),
                    id: String::new(),
                    context: 0,
                    sees: false,
                    settings: json!({}),
                },
                painter: None,
                session: None,
                session_length: None,
                past: None,
                shell,
                lent: vec![Lent {
                    name: "box__look".into(),
                    about: "Looks.".into(),
                    takes: json!({ "type": "object" }),
                }],
                work: "/work".into(),
                memory: "/memory".into(),
            };
            let told = Toolbox::of(&request, Path::new(OUTPUTS)).described();
            assert_eq!(
                told.as_array().unwrap().last().unwrap()["function"],
                json!({ "name": "box__look", "description": "Looks.", "parameters": { "type": "object" } })
            );
            told.to_string().contains("\"shell\"")
        };
        assert!(names(true) && !names(false));
    }
}
