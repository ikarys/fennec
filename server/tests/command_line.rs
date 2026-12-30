//! The words the installer and the services count on.

#![allow(clippy::unwrap_used)]

use std::process::{Command, Output};

/// Runs the program with these words.
fn fennec(words: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fennec"));
    command.args(words).output().unwrap()
}

#[test]
fn it_says_its_version() {
    let said = fennec(&["--version"]).stdout;
    let version = concat!("fennec ", env!("CARGO_PKG_VERSION"), "\n");
    assert_eq!(String::from_utf8(said).unwrap(), version);
}

#[test]
fn a_word_it_does_not_know_starts_nothing() {
    let refused = fennec(&["remote", "enable"]);
    assert!(!refused.status.success() && refused.stdout.is_empty());
    let why = String::from_utf8(refused.stderr).unwrap();
    assert!(why.contains("usage: fennec [serve | --version]"), "{why}");
}
