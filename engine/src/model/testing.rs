//! A model server that answers what it is told to.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};

use serde_json::{Value, json};

use crate::protocol::Served;

/// A server that answers once, then leaves. Gives what it was asked.
pub fn server(status: &str, body: String) -> (Served, JoinHandle<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let head = format!("HTTP/1.1 {status}\r\nconnection: close\r\n\r\n");
    let asked = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let (mut line, mut length) = (String::new(), 0);
        while reader.read_line(&mut line).unwrap() > 2 {
            let (name, value) = line.split_once(':').unwrap_or_default();
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap();
            }
            line.clear();
        }
        let mut asked = vec![0; length];
        reader.read_exact(&mut asked).unwrap();
        // A client that has heard enough leaves before the end.
        let _ = stream.write_all((head + &body).as_bytes());
        serde_json::from_slice(&asked).unwrap()
    });
    let served = Served {
        url,
        id: "small".into(),
        context: 1000,
        sees: false,
        settings: json!({ "chat_template_kwargs": { "enable_thinking": false } }),
    };
    (served, asked)
}

/// One event of an answer, with what it cost.
pub fn event(delta: &Value, ending: Option<&str>) -> String {
    let choice = json!({ "delta": delta, "finish_reason": ending });
    let usage = json!({ "prompt_tokens": 7, "completion_tokens": 2 });
    format!(
        "data: {}\n\n",
        json!({ "choices": [choice], "usage": usage })
    )
}
