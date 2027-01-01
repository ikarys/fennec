//! Fennec: a local agent that works on a copy, proves what it did, and lets you decide.

#![cfg_attr(test, allow(clippy::unwrap_used))]

mod config;
mod days;
mod engine;
mod error;
mod events;
mod factory;
mod fennec;
mod flow;
mod http;
mod http_json;
mod kept;
mod key;
mod library;
mod live;
mod machine;
mod mcp;
mod memory;
mod models;
mod preview;
mod profile;
mod review;
mod stop;
mod storage;
mod store;
#[cfg(test)]
mod tests;
mod workspace;

use std::error::Error;
use std::path::Path;
use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

use crate::config::Config;
use crate::engine::Engine;
use crate::engine::engines::Engines;
use crate::engine::own;
use crate::fennec::Fennec;

/// What it can be asked for on the command line. The rest is set in the page or in the environment.
const USAGE: &str = "usage: fennec [serve | --version]";

/// Starts Fennec or, in the sandbox, its engine for one turn: `fennec engine <request file>`.
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let words: Vec<_> = args.iter().map(|arg| arg.to_str().unwrap_or("")).collect();
    match words[..] {
        // `serve` is the word of the services that install.sh wrote for the first Fennec.
        [] | ["serve"] => serve(),
        ["--version" | "-V"] => {
            println!("fennec {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [own::COMMAND, _] => Ok(fennec_engine::run::main(
            Path::new(&args[1]),
            &mut std::io::stdin().lock(),
            &mut std::io::stdout().lock(),
        )?),
        _ => Err(USAGE.into()),
    }
}

/// Runs Fennec, until it is asked to leave.
#[tokio::main]
async fn serve() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    // Before anything is read or put back on its feet: a second Fennec must not touch the data of the first.
    let listener = TcpListener::bind(("127.0.0.1", config.port)).await?;
    let engine: Arc<dyn Engine> = Arc::new(Engines::new(&config)?);
    let app = Fennec::open(config, engine)?;
    // The key goes after the `#`: a browser keeps that part for itself.
    println!(
        "http://127.0.0.1:{}/#key={}",
        app.config.port,
        app.key.text()
    );
    app.start();
    let mut ended = signal(SignalKind::terminate())?;
    let mut asked = signal(SignalKind::interrupt())?;
    tokio::select! {
        served = http::serve(Arc::clone(&app), listener) => served?,
        _ = ended.recv() => {}
        _ = asked.recv() => {}
    }
    app.apps.leave();
    // The threads at work are left as they are: a work goes on by itself at the next start.
    std::process::exit(0)
}
