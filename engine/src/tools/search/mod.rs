//! Finds files, and texts in files. Both ask ripgrep, which skips what git ignores.

pub mod glob;
pub mod grep;

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

/// Always: hidden files count, the history of git does not, and the same search gives the same order.
const ALWAYS: [&str; 8] = [
    "--color=never",
    "--hidden",
    "--glob=!.git",
    "--sort=path",
    "--no-config",
    "--no-messages",
    "--no-require-git",
    "--ignore-file=/dev/stdin",
];

/// Lines ripgrep gives, the first `most` only, and whether there are more. Only looks at the files `wanted`, a glob.
fn search(
    folder: &Path,
    wanted: Option<&str>,
    args: &[&str],
    most: usize,
) -> Result<(Vec<String>, bool), String> {
    let cannot = |error| format!("The search cannot be run: {error}.");
    let mut child = Command::new("rg")
        .args(ALWAYS)
        .args(args)
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(cannot)?;
    if let Some(mut rules) = child.stdin.take() {
        rules
            .write_all(ignoring_others(wanted).as_bytes())
            .map_err(cannot)?;
    }
    let mut found = Vec::new();
    let mut lines = child.stdout.take().map(BufReader::new);
    let mut line = Vec::new();
    while let Some(lines) = lines.as_mut().filter(|_| found.len() <= most) {
        line.clear();
        if lines.read_until(b'\n', &mut line).map_err(cannot)? == 0 {
            break;
        }
        found.push(String::from_utf8_lossy(&line).trim_end().to_owned());
    }
    // Closed first: ripgrep then ends by itself when there is more than wanted.
    drop(lines);
    let mut error = String::new();
    if let Some(mut errors) = child.stderr.take() {
        // Without it, the search only looks like it found nothing.
        let _ = errors.read_to_string(&mut error);
    }
    child.wait().map_err(cannot)?;
    if found.is_empty() && !error.trim().is_empty() {
        return Err(error.trim().into());
    }
    let more = found.len() > most;
    found.truncate(most);
    Ok((found, more))
}

/// Rules that ignore all files but the ones wanted. The `--glob` of ripgrep would bring back what git ignores; these
/// rules come after the ones of git.
fn ignoring_others(wanted: Option<&str>) -> String {
    match wanted.map(|glob| glob.trim().split_at_checked(1).unwrap_or_default()) {
        None => String::new(),
        Some(("!", unwanted)) => format!("{unwanted}\n"),
        Some((first, rest)) => format!("*\n!*/\n!{first}{rest}\n"),
    }
}
