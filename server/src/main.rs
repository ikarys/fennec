//! Fennec: a local agent that works on a copy, proves what it did, and lets you decide.

#![cfg_attr(test, allow(clippy::unwrap_used))]

mod config;
mod engine;
mod error;
mod events;
mod factory;
mod fennec;
mod flow;
mod http;
mod http_json;
mod kept;
mod library;
mod models;
mod preview;
mod profile;
mod review;
mod stop;
mod store;
#[cfg(test)]
mod tests;
mod workspace;

use std::error::Error;
use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

use crate::config::Config;
use crate::engine::opencode::OpenCode;
use crate::fennec::Fennec;

/// Starts Fennec, until it is asked to leave.
#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    // Before anything is read or put back on its feet: a second Fennec must not touch the data of the first.
    let listener = TcpListener::bind(("127.0.0.1", config.port)).await?;
    let engine = Arc::new(OpenCode::new(&config)?);
    println!("http://127.0.0.1:{}", config.port);
    let app = Fennec::open(config, engine)?;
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
