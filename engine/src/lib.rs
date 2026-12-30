//! Fennec's agent engine: runs one turn of a local model with its tools.
//!
//! It is a process of its own, inside the sandbox. Stopping a turn is ending that process: what happened is on disk
//! at each step, and the next turn goes on from there.

#![cfg_attr(test, allow(clippy::unwrap_used))]

pub mod model;
pub mod protocol;
pub mod run;
pub mod session;
#[cfg(test)]
mod testing;
pub mod tools;
pub mod turn;

/// The parts of its memory that sessions need, to go on with them elsewhere.
pub const KEPT: [&str; 3] = [session::LOGS, session::PICTURES, run::OUTPUTS];
