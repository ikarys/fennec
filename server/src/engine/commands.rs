//! Commands Fennec runs by itself, without any model: the proofs of a work, and the app of a folder.

use std::io;
use std::path::Path;
use std::time::Duration;

use fennec_core::text::tail;

use crate::engine::sandbox::{Mounts, Sandbox, View};
use crate::engine::{Checked, process};
use crate::profile::timing;
use crate::stop::Stop;

/// Characters kept of what a check printed.
const OUTPUT_KEPT: usize = 3000;

/// Runs a proof command on a copy of `work`.
pub fn check(
    sandbox: &Sandbox,
    command: &str,
    work: &Path,
    stop: &Stop,
    timeout: Duration,
) -> io::Result<Checked> {
    let _span = timing::span("proof command");
    let view = View::open(work, true)?;
    let mut printed = String::new();
    let mut sandboxed = sandbox.command(view.path(), Mounts::default());
    sandboxed.args(["bash", "-c", command]);
    let ended = process::run(
        &mut sandboxed,
        &mut |line| printed.push_str(&line),
        stop,
        timeout,
    )?;
    let output = format!(
        "{}\n{}",
        tail(&printed, OUTPUT_KEPT).trim_end(),
        ended.errors
    )
    .trim()
    .to_owned();
    let passed = ended.code == Some(0);
    let ending = ended.code.map_or("stopped, or too long".into(), |code| {
        format!("exit code {code}, no output")
    });
    Ok(Checked {
        passed,
        output: if output.is_empty() { ending } else { output },
    })
}

/// Runs the app of a folder on a copy, until it ends or is stopped.
pub fn serve(
    sandbox: &Sandbox,
    work: &Path,
    port: u16,
    on_line: &mut dyn FnMut(String),
    stop: &Stop,
) -> io::Result<()> {
    let view = View::open(work, true)?;
    let mut command = sandbox.command(view.path(), Mounts::default());
    command.args([
        "env",
        &format!("PORT={port}"),
        "bash",
        "-c",
        "exec bash preview.sh 2>&1",
    ]);
    process::run(&mut command, on_line, stop, Duration::MAX).map(drop)
}
