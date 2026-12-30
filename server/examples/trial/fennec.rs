//! A Fennec of its own, driven through its HTTP API as the page does.

use std::error::Error;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use ureq::Agent;

use crate::door::Door;
use crate::tasks::Task;

/// Longest time given to one message.
const LONGEST: Duration = Duration::from_secs(1200);
/// Time between two looks at a conversation.
const PACE: Duration = Duration::from_millis(500);
/// Questions answered, or plans approved, for one message: more means that it goes round in circles.
const PUSHES: usize = 6;

/// The answer to every question.
const ADVICE: &str = "Do as you think best.";

/// A running Fennec.
#[derive(Debug)]
pub struct Fennec {
    /// The process, ours to end.
    process: Child,
    /// Where its API is.
    api: String,
    /// Where its data is. Left there, to look at afterwards.
    data: PathBuf,
    /// Speaks to it.
    http: Agent,
}

/// What came out of a task.
#[derive(Debug)]
pub struct Done {
    /// The folder the agent worked in.
    pub work: PathBuf,
    /// All it said after the last message of the user.
    pub answer: String,
    /// How long it took.
    pub took: Duration,
    /// Tokens read.
    pub read: u64,
    /// Tokens written.
    pub written: u64,
    /// Tools used.
    pub steps: usize,
}

impl Fennec {
    /// Starts one, beside this program: `target/<profile>/fennec`.
    pub fn start(door: &Door) -> Result<Self, Box<dyn Error>> {
        let here = std::env::current_exe()?;
        let program = here
            .ancestors()
            .nth(2)
            .ok_or("no build folder")?
            .join("fennec");
        // Free now, and taken again at once.
        let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let data = tempfile::Builder::new()
            .prefix("fennec-trial-")
            .tempdir()?
            .keep();
        println!("works in {}", data.display());
        let process = Command::new(program)
            .env("FENNEC_DATA", &data)
            .env("FENNEC_PORT", port.to_string())
            // The door refuses all: no model is ever loaded or stopped by a trial.
            .env("FENNEC_HOMINFER", &door.url)
            .spawn()?;
        let started = Self {
            process,
            api: format!("http://127.0.0.1:{port}/api"),
            data,
            http: Agent::new_with_defaults(),
        };
        for _ in 0..60 {
            if started.get("/status").is_ok() {
                return Ok(started);
            }
            thread::sleep(PACE);
        }
        Err("Fennec does not answer".into())
    }

    /// Does a task, from its first message to its last.
    pub fn work(&self, task: &Task, door: &Door) -> Result<Done, Box<dyn Error>> {
        let made = self.post("/conversations", &json!({ "source": "" }))?;
        let id = made["id"].as_str().ok_or("no conversation was made")?;
        let work = self.data.join(id).join("work");
        std::fs::create_dir_all(&work)?;
        task.give(&work)?;
        let start = Instant::now();
        let mut told = made.clone();
        let mut before = 0;
        for said in task.said {
            before = messages(&told).len();
            told = self.say(id, &said.replace("<<door>>", &door.url))?;
        }
        let heard = messages(&told);
        let answers: Vec<_> = heard[before.min(heard.len())..]
            .iter()
            .filter(|message| message["role"] != "user")
            .filter_map(|message| message["text"].as_str())
            .collect();
        Ok(Done {
            work,
            answer: answers.join("\n"),
            took: start.elapsed(),
            read: told["usage"]["input"].as_u64().unwrap_or(0),
            written: told["usage"]["output"].as_u64().unwrap_or(0),
            steps: steps(&told),
        })
    }

    /// Says something and waits for the end, taking the agent's own advice when it asks.
    fn say(&self, id: &str, text: &str) -> Result<Value, Box<dyn Error>> {
        let (at, start) = (format!("/conversations/{id}"), Instant::now());
        self.post(&format!("{at}/messages"), &json!({ "text": text }))?;
        for _ in 0..PUSHES {
            let told = self.rest(&at, start)?;
            let push = match told["phase"].as_str() {
                Some("ready") => ("start", json!({})),
                _ if !questions(&told).is_empty() => {
                    let answers = vec![ADVICE; questions(&told).len()];
                    ("answers", json!({ "answers": answers }))
                }
                _ => return Ok(told),
            };
            self.post(&format!("{at}/{}", push.0), &push.1)?;
        }
        self.rest(&at, start)
    }

    /// Waits until the conversation is at rest. One that lasts too long is stopped.
    fn rest(&self, at: &str, start: Instant) -> Result<Value, Box<dyn Error>> {
        let (mut quiet, mut stopped) = (0, false);
        loop {
            thread::sleep(PACE);
            let told = self.get(at)?;
            let phase = told["phase"].as_str().unwrap_or_default();
            let works = told["busy"] == true || ["framing", "queued", "working"].contains(&phase);
            // A plan begins just after the answer that asks for it: one quiet look is not enough.
            quiet = if works { 0 } else { quiet + 1 };
            if quiet > 2 {
                return Ok(told);
            }
            if start.elapsed() > LONGEST && !stopped {
                self.post(&format!("{at}/stop"), &json!({}))?;
                stopped = true;
            }
        }
    }

    /// Reads an address of the API.
    fn get(&self, path: &str) -> Result<Value, Box<dyn Error>> {
        let url = format!("{}{path}", self.api);
        Ok(self.http.get(url).call()?.body_mut().read_json()?)
    }

    /// Posts to an address of the API.
    fn post(&self, path: &str, body: &Value) -> Result<Value, Box<dyn Error>> {
        let url = format!("{}{path}", self.api);
        Ok(self
            .http
            .post(url)
            .send_json(body)?
            .body_mut()
            .read_json()?)
    }
}

impl Drop for Fennec {
    fn drop(&mut self) {
        // Already gone is just as well.
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// The log of a conversation.
fn messages(told: &Value) -> &[Value] {
    told["messages"].as_array().map_or(&[], Vec::as_slice)
}

/// What the agent asks, and waits to know.
fn questions(told: &Value) -> &[Value] {
    told["questions"].as_array().map_or(&[], Vec::as_slice)
}

/// How many tools were used: for the answers, for each task of a plan, and for a work in one piece.
fn steps(told: &Value) -> usize {
    let progress = &told["sheet"]["progress"];
    let tasks = progress["tasks"].as_array().map_or(&[][..], Vec::as_slice);
    let done = messages(told).iter().chain(tasks).chain([progress]);
    done.filter_map(|done| done["work"]["rows"].as_array())
        .flatten()
        .filter(|row| row["row"] == "step" && row["kind"] != "think")
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_are_counted_wherever_they_were_used_and_thoughts_are_not() {
        let work = json!({ "rows": [
            { "row": "words" }, { "row": "step", "kind": "think" }, { "row": "step", "kind": "run" },
        ] });
        let told = json!({
            "messages": [{ "work": work }, { "work": null }],
            "sheet": { "progress": { "tasks": [{ "work": work }], "work": work } },
        });
        assert_eq!((steps(&told), steps(&json!({}))), (3, 0));
    }
}
