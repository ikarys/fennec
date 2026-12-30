//! Takes the files the user hands with a message.

use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, header};
use fennec_core::handed::Handed;
use serde::Deserialize;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::http::blocking;
use crate::workspace::handed;

/// Largest file taken.
pub const LARGEST: usize = 25 * 1024 * 1024;
/// How a file is sent. No other site can send this type without the browser asking first.
const BYTES: &str = "application/octet-stream";

/// A file that comes.
#[derive(Debug, Deserialize)]
pub struct Named {
    /// Its name, as the user has it.
    name: String,
}

/// Keeps a file where the agent of a conversation works, and says where, and how to show it: the message that goes with it names it.
pub async fn take(
    State(app): State<Arc<Fennec>>,
    Path(id): Path<String>,
    Query(file): Query<Named>,
    headers: HeaderMap,
    bytes: std::result::Result<Bytes, BytesRejection>,
) -> Result<Json<Option<Handed>>> {
    if headers
        .get(header::CONTENT_TYPE)
        .is_none_or(|kind| kind != BYTES)
    {
        return Err(ApiError::new(415, "A file is sent as bytes"));
    }
    let bytes = bytes.map_err(|_| ApiError::new(413, "This file is too big: 25 MB at most"))?;
    if bytes.is_empty() {
        return Err(ApiError::invalid("This file is empty"));
    }
    let kept = blocking(app, move |app| {
        // Only for a conversation there is.
        app.store.get(&id)?;
        handed::keep(&app.store.copies(&id).work(), &file.name, &bytes)
    });
    Ok(Json(Handed::at(&kept.await?)))
}
