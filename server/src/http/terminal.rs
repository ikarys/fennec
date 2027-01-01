//! The terminal of a session, over a socket, and the word of the user on what the agent asks to run.
//!
//! It gives all their rights on the machine: like any address of the API, it takes the key and refuses other sites.

use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::response::Response;
use fennec_core::machine::Word;
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::broadcast::error::RecvError;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::http::blocking;
use crate::http::body::Body;
use crate::http::conversations::act;
use crate::machine::{self, terminal::Terminal};

/// Empties the screen of a page, before all is shown again.
const RESET: &[u8] = b"\x1bc";

/// A block of the chat to run.
#[derive(Debug, Deserialize)]
pub struct Block {
    /// What it holds.
    text: String,
}

/// What the user says of a command that waits.
#[derive(Debug, Deserialize)]
pub struct Decided {
    /// Which one.
    number: u64,
    /// What to do with it.
    word: Word,
}

/// The size of the page that shows a terminal, in characters.
#[derive(Debug, Deserialize)]
struct Size {
    /// Its width.
    cols: u16,
    /// Its height.
    rows: u16,
}

/// Runs a block of the chat in the terminal of its session.
pub async fn run(
    State(app): State<Arc<Fennec>>,
    Path(id): Path<String>,
    Body(block): Body<Block>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        app.machine.terminals.run(app, id, &block.text)
    })
    .await
}

/// Lets a command of the agent run, or not.
pub async fn decide(
    State(app): State<Arc<Fennec>>,
    Path(id): Path<String>,
    Body(Decided { number, word }): Body<Decided>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        machine::answer(app, id, number, word)
    })
    .await
}

/// Shows the terminal of a session, started when there is none.
pub async fn show(
    State(app): State<Arc<Fennec>>,
    Path(id): Path<String>,
    socket: WebSocketUpgrade,
) -> Result<Response> {
    let terminal = blocking(app, move |app| app.machine.terminals.open(app, &id)).await?;
    Ok(socket.on_upgrade(|socket| link(terminal, socket)))
}

/// Shows the terminal where the user logs in to an agent, or out of it.
pub async fn door(
    State(app): State<Arc<Fennec>>,
    Path((agent, way)): Path<(String, String)>,
    socket: WebSocketUpgrade,
) -> Result<Response> {
    let comes_in = match way.as_str() {
        "in" => true,
        "out" => false,
        _ => return Err(ApiError::missing("there is no such way")),
    };
    let terminal = blocking(app, move |app| {
        app.machine.terminals.door(app, &agent, comes_in)
    })
    .await?;
    Ok(socket.on_upgrade(|socket| link(terminal, socket)))
}

/// Links a page and a terminal until one of them leaves. The first piece is what it shows already.
pub async fn link(terminal: Arc<Terminal>, mut socket: WebSocket) {
    let (shown, mut news) = terminal.look();
    if socket.send(Message::Binary(shown)).await.is_err() {
        return;
    }
    while !terminal.is_over() {
        let piece = tokio::select! {
            said = socket.recv() => match said {
                Some(Ok(Message::Binary(keys))) if press(&terminal, keys.clone()).await => continue,
                Some(Ok(Message::Text(size))) => {
                    if let Ok(Size { cols, rows }) = serde_json::from_str(&size) {
                        terminal.resize(cols, rows);
                    }
                    continue;
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                _ => return,
            },
            heard = news.recv() => match heard {
                Ok(piece) => piece,
                Err(RecvError::Lagged(_)) => {
                    let (shown, next) = terminal.look();
                    news = next;
                    [RESET, &shown].concat().into()
                }
                Err(RecvError::Closed) => break,
            },
        };
        if socket.send(Message::Binary(piece)).await.is_err() {
            return;
        }
    }
    // An error only means that the page left first.
    let _ = socket.send(Message::Close(None)).await;
}

/// Types what the user typed, away from the threads that answer. False once it cannot.
async fn press(terminal: &Arc<Terminal>, keys: Bytes) -> bool {
    let terminal = Arc::clone(terminal);
    let pressed = tokio::task::spawn_blocking(move || terminal.press(&keys)).await;
    matches!(pressed, Ok(Ok(())))
}
