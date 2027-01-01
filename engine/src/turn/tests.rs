//! Turns with a script in place of the model.

use std::cell::RefCell;
use std::collections::VecDeque;

use fennec_core::mcp::Lent;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::*;
use crate::model::{Ending, Piece, Tokens};
use crate::session::tokens;
use crate::tools::Tool;

/// Answers what it was told to, in order, and keeps what it was asked.
#[derive(Default)]
struct Script {
    answers: RefCell<VecDeque<Result<Answer, Failure>>>,
    asked: RefCell<Vec<Vec<Value>>>,
}

impl Model for Script {
    fn answer(
        &self,
        prompt: &Prompt<'_>,
        hear: &mut dyn FnMut(Piece<'_>),
    ) -> Result<Answer, Failure> {
        self.asked.borrow_mut().push(prompt.messages.to_vec());
        let next = self.answers.borrow_mut().pop_front();
        if let Some(Ok(answer)) = &next {
            hear(Piece::Text(&answer.text));
        }
        next.unwrap_or_else(|| Err(Failure::Refused("the script is over".into())))
    }
}

/// Gives back what it is given, or fails.
struct Echo;

impl Tool for Echo {
    fn name(&self) -> &'static str {
        "echo"
    }

    fn about(&self) -> &'static str {
        "Says it again."
    }

    fn takes(&self) -> Value {
        json!({ "type": "object" })
    }

    fn run(&self, args: &Args) -> Result<Output, String> {
        args.text("path").map(|text| text.to_owned().into())
    }
}

/// A turn on a memory of its own.
struct Stage {
    memory: TempDir,
    script: Script,
    context: u64,
    /// What the reports that wait for an answer get, in order.
    given: VecDeque<Value>,
    reports: Vec<Report>,
}

impl Stage {
    fn new(answers: impl IntoIterator<Item = Result<Answer, Failure>>) -> Self {
        Self {
            memory: tempfile::tempdir().unwrap(),
            script: Script {
                answers: RefCell::new(answers.into_iter().collect()),
                ..Script::default()
            },
            context: 100_000,
            given: VecDeque::new(),
            reports: Vec::new(),
        }
    }

    /// Runs a turn. Gives its end, and the session as it is on disk.
    fn run(&mut self, session: Option<&str>) -> (Result<String, Failed>, Session) {
        self.with(session, |turn| turn.run("do it"))
    }

    /// Does something with a turn. Gives what came of it, and the session as it is on disk.
    fn with<T>(
        &mut self,
        session: Option<&str>,
        act: impl FnOnce(&mut Turn<'_>) -> T,
    ) -> (T, Session) {
        let mut session = Session::open(self.memory.path(), session, None).unwrap();
        let mut tools = Toolbox::new(vec![Box::new(Echo)]);
        tools.lent = vec![Lent {
            name: "box__drop".into(),
            about: "Drops it.".into(),
            takes: json!({}),
        }];
        let ended = act(&mut Turn {
            model: &self.script,
            tools: &tools,
            rules: "rules",
            context: self.context,
            session: &mut session,
            report: &mut |report| self.reports.push(report),
            answer: &mut || self.given.pop_front().unwrap_or_default(),
        });
        let kept = Session::open(self.memory.path(), Some(session.id()), None).unwrap();
        (ended, kept)
    }

    /// The last thing the model read at a request.
    fn read_last(&self, request: usize) -> String {
        let asked = self.script.asked.borrow();
        let last = asked[request].last().unwrap();
        last["content"].as_str().unwrap().into()
    }

    fn requests(&self) -> usize {
        self.script.asked.borrow().len()
    }
}

#[allow(clippy::unnecessary_wraps)]
fn says(text: &str) -> Result<Answer, Failure> {
    Ok(Answer {
        text: text.into(),
        ..Answer::default()
    })
}

#[allow(clippy::unnecessary_wraps)]
fn ends(text: &str, ending: Ending) -> Result<Answer, Failure> {
    Ok(Answer {
        text: text.into(),
        ending,
        ..Answer::default()
    })
}

#[allow(clippy::unnecessary_wraps)]
fn calls(arguments: &str) -> Result<Answer, Failure> {
    Ok(Answer {
        text: "I look first.".into(),
        calls: vec![Call {
            id: String::new(),
            name: "echo".into(),
            arguments: arguments.into(),
        }],
        ..Answer::default()
    })
}

#[allow(clippy::unnecessary_wraps)]
fn costs(answer: Result<Answer, Failure>, read: u64) -> Result<Answer, Failure> {
    answer.map(|answer| Answer {
        tokens: Tokens {
            read,
            ..Tokens::default()
        },
        ..answer
    })
}

fn unreachable() -> Result<Answer, Failure> {
    Err(Failure::Unreachable("nobody".into()))
}

#[test]
fn the_model_is_waited_for_with_the_size_of_what_it_was_given() {
    let mut stage = Stage::new([costs(calls("{}"), 500), says("done")]);
    stage.run(None).0.unwrap();
    let waits = stage.reports.iter().filter_map(|report| match report {
        Report::Waiting { tokens } => Some(*tokens),
        _ => None,
    });
    let [first, second] = waits.collect::<Vec<_>>()[..] else {
        panic!("{:?}", stage.reports);
    };
    assert!((20..200).contains(&first), "rules and tools too: {first}");
    assert!(
        (500..600).contains(&second),
        "as the server counts: {second}"
    );
    assert!(matches!(stage.reports[0], Report::Waiting { .. }));
}

#[test]
fn a_tool_runs_then_the_model_answers() {
    let mut stage = Stage::new([calls(r#"{"path":"a.rs"}"#), says("done")]);
    let (ended, session) = stage.run(None);
    assert_eq!(
        ended.unwrap(),
        "done",
        "what comes before a tool is not the answer"
    );
    assert_eq!(stage.read_last(1), "a.rs");
    assert_eq!(session.entries().len(), 4);
    let steps = stage.reports.iter().filter_map(|report| match report {
        Report::Step { text } => Some(text.as_str()),
        _ => None,
    });
    assert_eq!(steps.collect::<Vec<_>>(), ["echo a.rs"]);
    let spent = |kind| {
        let of_kind = |report: &&Report| matches!(report, Report::Spent { on, .. } if *on == kind);
        stage.reports.iter().filter(of_kind).count()
    };
    assert_eq!((spent(Work::Model), spent(Work::Tool)), (2, 1));
}

#[test]
fn what_the_user_says_meanwhile_is_read_after_the_tools_of_a_round() {
    let mut stage = Stage::new([
        calls(r#"{"path":"a.rs"}"#),
        calls(r#"{"path":"b.rs"}"#),
        says("done"),
    ]);
    stage.given = [Value::Null, json!("in blue")].into();
    let (ended, session) = stage.run(None);
    assert_eq!(ended.unwrap(), "done");
    assert_eq!(stage.read_last(1), "a.rs", "nothing was said");
    assert_eq!(stage.read_last(2), "in blue");
    let asked = stage.script.asked.borrow();
    let before = asked[1].len();
    assert_eq!(
        asked[1][..],
        asked[2][..before],
        "what was read stays as it was"
    );
    let [
        ..,
        Entry::Returned { .. },
        Entry::Asked { text },
        Entry::Answered { .. },
    ] = session.entries()
    else {
        panic!("after the result: {:?}", session.entries());
    };
    assert_eq!(text, "in blue");
    let between = |report: &&Report| **report == Report::Between;
    assert_eq!(stage.reports.iter().filter(between).count(), 2);
}

#[test]
fn a_step_is_told_from_its_start_to_what_it_came_to() {
    let mut stage = Stage::new([calls(r#"{"path":"a.rs"}"#), calls("{}"), says("done")]);
    stage.run(None).0.unwrap();
    let told = stage.reports.iter().filter_map(|report| match report {
        Report::Said { text } | Report::Step { text } => Some(text.clone()),
        Report::Done { gave, detail, .. } => {
            Some(format!("{gave:?} {} {}", detail.title, detail.text))
        }
        _ => None,
    });
    let expected = [
        "I look first.",
        "echo a.rs",
        "Nothing a.rs a.rs",
        "I look first.",
        "echo",
        "Refused  Error: `path` is missing: it must be a text.",
        "done",
    ];
    assert_eq!(told.collect::<Vec<_>>(), expected);
}

#[test]
fn a_lent_tool_is_asked_for_and_what_it_gives_is_read() {
    let ask = |arguments: &str| {
        let mut answer = calls(arguments).unwrap();
        answer.calls[0].name = "box__drop".into();
        Ok(answer)
    };
    let mut stage = Stage::new([ask(r#"{"id":7}"#), ask("{}"), ask("{}"), says("done")]);
    let gone = json!({ "text": "gone", "picture": null, "failed": false });
    let held = json!({ "text": "held", "picture": null, "failed": true });
    // Between two calls the user is listened to, and says nothing. The last call has no answer.
    stage.given = [gone, Value::Null, held].into();
    let (ended, _) = stage.run(None);
    assert_eq!(ended.unwrap(), "done");
    assert_eq!(stage.read_last(1), "gone");
    assert_eq!(stage.read_last(2), "Error: held");
    assert_eq!(stage.read_last(3), "Error: box__drop gave no answer.");
    let asked = stage.reports.iter().filter_map(|report| match report {
        Report::Step { text } => Some(text.clone()),
        Report::Call { tool, args } => Some(format!("call {tool} {}", json!(args))),
        _ => None,
    });
    assert_eq!(
        asked.take(4).collect::<Vec<_>>(),
        [
            r#"box__drop {"id":7}"#,
            r#"call box__drop {"id":7}"#,
            "box__drop",
            "call box__drop {}"
        ]
    );
}

#[test]
fn a_session_goes_on_from_the_same_beginning() {
    let mut stage = Stage::new([says("one"), says("two")]);
    let (_, session) = stage.run(None);
    let (ended, _) = stage.run(Some(session.id()));
    assert_eq!(ended.unwrap(), "two");
    let asked = stage.script.asked.borrow();
    assert!(asked[1].starts_with(&asked[0]));
    assert_eq!(asked[1].len(), 3);
}

#[test]
fn a_tool_that_fails_or_does_not_exist_is_told_to_the_model() {
    let mut unknown = calls("{}").unwrap();
    unknown.calls[0].name = "fly".into();
    let mut stage = Stage::new([calls("{}"), calls(r#"{"path":"#), Ok(unknown), says("ok")]);
    assert_eq!(stage.run(None).0.unwrap(), "ok");
    assert!(stage.read_last(1).starts_with("Error: `path` is missing"));
    assert!(stage.read_last(2).contains("not valid JSON"));
    assert!(
        stage
            .read_last(3)
            .contains("The tools are: echo, box__drop.")
    );
}

#[test]
fn arguments_that_are_not_json_are_not_sent_back() {
    let mut stage = Stage::new([
        calls("{\"path\":\"half"),
        calls("{\"path\":\"a\nb\",}"),
        says("ok"),
    ]);
    stage.run(None).0.unwrap();
    let asked = stage.script.asked.borrow();
    let sent = |at: usize| asked[2][at]["tool_calls"][0]["function"]["arguments"].clone();
    assert_eq!(
        (sent(1), sent(3)),
        (json!("{}"), json!(r#"{"path":"a\nb"}"#))
    );
}

#[test]
fn what_was_sent_is_sent_again_as_it_was_from_one_turn_to_the_next() {
    let script = vec![
        calls(r#"{"text": "b",  "a": 1}"#),
        calls(r#"{"text":"c",}"#),
        says("done"),
        calls(r#"{"text": "d"}"#),
        says("done again"),
    ];
    let mut place = Stage::new(script);
    place.given = VecDeque::from([json!("in blue")]);
    let (_, session) = place.run(None);
    place.run(Some(session.id())).0.unwrap();
    let asked = place.script.asked.borrow();
    assert_eq!(asked.len(), 5);
    for (before, after) in asked.iter().zip(asked.iter().skip(1)) {
        assert!(after.starts_with(before), "{before:?}\n{after:?}");
    }
}

#[test]
fn a_server_that_does_not_answer_is_asked_again_three_times() {
    let mut stage = Stage::new([unreachable(), unreachable(), unreachable(), says("back")]);
    assert_eq!(stage.run(None).0.unwrap(), "back");
    let mut stage = Stage::new((0..9).map(|_| unreachable()));
    let failed = stage.run(None).0.unwrap_err();
    assert_eq!(
        (failed.to_string().as_str(), stage.requests()),
        ("nobody", 4)
    );
}

#[test]
fn a_refusal_is_not_asked_again() {
    let mut stage = Stage::new([Err(Failure::Refused("no".into())), says("never")]);
    assert_eq!(stage.run(None).0.unwrap_err().to_string(), "no");
    assert_eq!(stage.requests(), 1);
}

#[test]
fn an_answer_cut_midway_goes_on() {
    let mut stage = Stage::new([
        ends("one, ", Ending::Cut),
        ends("two, ", Ending::Broken),
        says("three"),
    ]);
    assert_eq!(stage.run(None).0.unwrap(), "one, two, three");
    assert!(stage.read_last(1).starts_with("Go on exactly"));
    assert!(
        stage
            .read_last(2)
            .starts_with("Your answer was interrupted")
    );
}

#[test]
fn an_answer_that_never_ends_is_given_as_it_is() {
    let mut stage = Stage::new((0..9).map(|_| ends("more ", Ending::Cut)));
    let (ended, session) = stage.run(None);
    assert_eq!(ended.unwrap(), "more more more more");
    let last = session.entries().last();
    assert!(
        matches!(last, Some(Entry::Answered { .. })),
        "nothing waits before what the user says next"
    );
    let mut stage = Stage::new((0..9).map(|_| says("  ")));
    assert!(matches!(stage.run(None).0, Err(Failed::Silent)));
}

#[test]
fn doing_the_same_thing_again_and_again_is_told_then_stopped() {
    let mut stage = Stage::new((0..20).map(|_| calls(r#"{"path":"a"}"#)));
    assert!(matches!(stage.run(None).0, Err(Failed::Stuck)));
    assert_eq!(stage.requests(), 8);
    assert_eq!(stage.read_last(2), "a");
    assert!(stage.read_last(3).contains("take another way"));
}

#[test]
fn a_turn_has_an_end() {
    let different = |at: usize| calls(&format!(r#"{{"path":"{at}"}}"#));
    let mut stage = Stage::new((0..ROUNDS + 1).map(different));
    assert!(matches!(stage.run(None).0, Err(Failed::Endless)));
    assert_eq!(stage.requests(), ROUNDS);
}

#[test]
fn a_long_conversation_is_summed_up_before_it_overflows() {
    let mut stage = Stage::new([
        costs(calls(r#"{"path":"a"}"#), 90_000),
        says("the summary"),
        says("done"),
    ]);
    let (ended, session) = stage.run(None);
    assert_eq!(ended.unwrap(), "done");
    assert_eq!(stage.read_last(1), SUM_UP_SENT);
    let asked = stage.script.asked.borrow();
    assert!(
        asked[1].starts_with(&asked[0]),
        "the server reuses what it read"
    );
    assert_eq!(asked[2].len(), 1);
    let summed_up = |report: &Report| matches!(report, Report::Done { detail, .. } if detail.text == "the summary");
    assert!(stage.reports.iter().any(summed_up));
    let said = |report: &Report| matches!(report, Report::Said { text } if text == "the summary");
    assert!(
        !stage.reports.iter().any(said),
        "it is not said to the user"
    );
    let read = asked[2][0]["content"].as_str().unwrap();
    assert!(read.contains("the summary") && read.contains("<request>\ndo it\n</request>"));
    assert!(matches!(session.entries()[3], Entry::Compacted { .. }));
}

#[test]
fn a_conversation_is_summed_up_when_asked_and_waits_for_the_user() {
    let mut stage = Stage::new([
        costs(says("done"), 50_000),
        costs(says("the summary"), 50_100),
        says("next done"),
    ]);
    let (_, session) = stage.run(None);
    let id = session.id().to_owned();
    let context = |stage: &Stage| {
        tokens::total(stage.memory.path(), Some(&id))
            .unwrap()
            .context
    };
    assert_eq!(context(&stage), 50_000);
    let (summed_up, session) = stage.with(Some(&id), |turn| turn.compact());
    summed_up.unwrap();
    assert!(matches!(
        session.entries().last(),
        Some(Entry::Compacted { .. })
    ));
    assert!(context(&stage) < 1_000, "what it holds is known at once");
    stage.run(Some(&id)).0.unwrap();
    let read = stage.read_last(2);
    assert!(read.contains("the summary") && read.ends_with("answer that.\n\ndo it"));
    assert!(
        !read.contains("Go on with it"),
        "the last request was answered"
    );
}

#[test]
fn a_summary_that_was_asked_for_and_fails_says_so() {
    let mut stage = Stage::new([says("done"), says(""), says("")]);
    let (_, session) = stage.run(None);
    let (summed_up, after) = stage.with(Some(session.id()), |turn| turn.compact());
    assert!(matches!(summed_up, Err(Failed::Unsummed)));
    assert_eq!(after.entries(), session.entries());
}

/// The request for a summary, as it is sent.
const SUM_UP_SENT: &str = include_str!("../../prompts/sum_up.md");

#[test]
fn a_conversation_the_server_refuses_as_too_long_is_summed_up() {
    let mut stage = Stage::new([
        Err(Failure::Full),
        Err(Failure::Full), // even the request for a summary: it is sent again, shorter
        says("the summary"),
        says("done"),
    ]);
    assert_eq!(stage.run(None).0.unwrap(), "done");
    assert_eq!(stage.requests(), 4);
}

#[test]
fn a_summary_that_fails_loses_nothing() {
    let mut stage = Stage::new([
        costs(calls(r#"{"path":"a"}"#), 90_000),
        says(""),
        says(""),
        says("done"),
    ]);
    let (ended, session) = stage.run(None);
    assert_eq!(ended.unwrap(), "done");
    let is_summary = |entry: &Entry| matches!(entry, Entry::Compacted { .. });
    assert!(!session.entries().iter().any(is_summary));
}

#[test]
fn only_a_whole_summary_replaces_the_conversation() {
    for bad in [ends("## Go", Ending::Cut), calls(r#"{"path":"a"}"#)] {
        let mut stage = Stage::new([
            costs(calls(r#"{"path":"a"}"#), 90_000),
            bad,
            says("the summary"),
            says("done"),
        ]);
        assert_eq!(stage.run(None).0.unwrap(), "done");
        let again = stage.read_last(2);
        assert!(again.starts_with(SUM_UP_SENT) && again.contains("only the summary"));
        assert!(stage.read_last(3).contains("the summary"));
    }
}

#[test]
fn a_change_that_was_refused_is_not_told_as_done() {
    let write = |id: &str| Call {
        id: id.into(),
        name: "write".into(),
        arguments: format!(r#"{{"path":"{id}"}}"#),
    };
    let entries = [
        Entry::from(Answer {
            calls: vec![write("good"), write("bad")],
            ..says("").unwrap()
        }),
        Entry::Returned {
            call: "good".into(),
            text: "Written.".into(),
            picture: None,
        },
        Entry::Returned {
            call: "bad".into(),
            text: format!("{REFUSED}no such place"),
            picture: None,
        },
    ];
    assert!(compaction::changed(&entries).iter().eq(["good"]));
}

#[test]
fn a_call_cut_midway_is_not_run() {
    let mut cut = calls(r#"{"path":"a","timeout":1"#).unwrap();
    cut.ending = Ending::Cut;
    let mut stage = Stage::new([Ok(cut), says("done")]);
    let (_, session) = stage.run(None);
    let said = |entry: &Entry| matches!(entry, Entry::Returned { text, .. } if text.contains("nothing was done"));
    assert!(session.entries().iter().any(said));
}

#[test]
fn what_was_spent_is_counted() {
    let mut stage = Stage::new([costs(calls("{}"), 10), costs(says("done"), 20)]);
    let (_, session) = stage.run(None);
    let spent = crate::session::tokens::total(stage.memory.path(), Some(session.id())).unwrap();
    assert_eq!((spent.input, spent.context), (30, 20));
}
