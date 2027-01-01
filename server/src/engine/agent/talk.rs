//! Speaks with a program by lines of JSON, both ways, until it has nothing more to do.

use std::io::{self, PipeWriter, Write};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::engine::process::{self, Ended};
use crate::stop::Stop;

/// Who hears a program: each of its lines comes with how to answer it. Once it gives `true` the input of the program is
/// closed, and it leaves.
pub type Hears<'a> = dyn FnMut(&str, &mut dyn FnMut(Value)) -> bool + 'a;

/// Runs a program to its end. It is told `first` without waiting.
pub fn talk(
    mut command: Command,
    first: Vec<Value>,
    hears: &mut Hears,
    stop: &Stop,
    timeout: Duration,
) -> io::Result<Ended> {
    let (input, words) = io::pipe()?;
    let (say, lines) = mpsc::channel();
    thread::scope(|scope| {
        // Apart: a long message does not fit in the pipe before the program reads it.
        scope.spawn(|| write(words, lines));
        for line in first {
            let _ = say.send(line);
        }
        let mut say = Some(say);
        let ended = process::run_with(
            &mut command,
            input.into(),
            &mut |line| {
                let mut tell = |answer| drop(say.as_ref().map(|say| say.send(answer)));
                if hears(&line, &mut tell) {
                    say = None;
                }
            },
            stop,
            timeout,
        );
        // It holds the other end of the pipe: who still writes would wait for ever.
        drop(command);
        ended
    })
}

/// Writes lines to the program until nobody has any, or it left.
fn write(mut to: PipeWriter, lines: Receiver<Value>) {
    for line in lines {
        if writeln!(to, "{line}").is_err() {
            return;
        }
    }
}
