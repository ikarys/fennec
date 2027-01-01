//! What a conversation takes of the memory of its model, and summing it up.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use fennec_core::context::set_apart;
use fennec_core::conversation::Conversation;
use fennec_core::view::context::{Gauge, Makeup};
use fennec_engine::session::history::estimated;
use serde_json::Value;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::flow::compact;
use crate::http::blocking;
use crate::http::body::Body;
use crate::http::conversations::act;

/// How full the model of a conversation is. `None` before its first answer.
pub fn gauge(app: &Fennec, c: &Conversation) -> Option<Gauge> {
    // Its server is only asked when there is something to compare.
    c.usage?;
    Gauge::of(c, app.models.status(c.thinks_with()).room())
}

/// What a conversation is made of, for its model.
pub async fn show(State(app): State<Arc<Fennec>>, Path(id): Path<String>) -> Result<Json<Makeup>> {
    let read = blocking(app, move |app| {
        let c = app.store.get(&id)?;
        let session = c.session.as_deref().filter(|_| c.usage.is_some());
        let session = session.ok_or_else(|| ApiError::missing("Nothing was said yet"))?;
        let memory = app.store.copies(&id).engine();
        let mut parts = app.engine.makeup(&memory, session, c.session_length);
        if let (Some(parts), Some(told)) = (&mut parts, &c.remembers) {
            set_apart(parts, estimated(told) as u64);
        }
        let room = app.models.status(c.thinks_with()).room();
        Ok(Makeup::of(&c, parts.unwrap_or_default(), room))
    });
    read.await.map(Json)
}

/// Has it summed up.
pub async fn compact(
    State(app): State<Arc<Fennec>>,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, compact::begin).await
}
