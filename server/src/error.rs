//! What a refused request answers.

use std::io;

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use fennec_core::conversation::Refused;
use serde_json::json;

/// Result of anything a request asks for.
pub type Result<T> = std::result::Result<T, ApiError>;

/// A refusal, with the status it answers and a text for the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct ApiError {
    /// HTTP status.
    pub status: u16,
    /// What the user reads.
    pub message: String,
    /// What the system said of it, "" when the message holds it all.
    pub detail: String,
}

impl ApiError {
    /// Any status.
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            detail: String::new(),
        }
    }

    /// The request makes no sense.
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(400, message)
    }

    /// What it asks for does not exist.
    pub fn missing(message: impl Into<String>) -> Self {
        Self::new(404, message)
    }

    /// The system refused: `what` did not happen, and why.
    pub fn of_system(what: &str, error: &io::Error) -> Self {
        Self {
            detail: error.to_string(),
            ..Self::new(500, format!("{what}: {}.", why(error)))
        }
    }

    /// Not now.
    pub fn busy(message: impl Into<String>) -> Self {
        Self::new(409, message)
    }
}

impl From<Refused> for ApiError {
    fn from(refused: Refused) -> Self {
        Self::busy(refused.0)
    }
}

impl From<io::Error> for ApiError {
    fn from(error: io::Error) -> Self {
        // What Fennec says itself is already made to be read.
        if error.raw_os_error().is_none() {
            return Self::new(500, error.to_string());
        }
        Self::of_system("That did not work", &error)
    }
}

/// Why the system refused, in plain words.
fn why(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::ReadOnlyFilesystem => "this place is read-only",
        io::ErrorKind::PermissionDenied => "Fennec has no right to do it there",
        io::ErrorKind::StorageFull => "the disk is full",
        io::ErrorKind::NotFound => "a file or a folder is no longer there",
        _ => "the system refused",
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let body = if self.detail.is_empty() {
            json!({ "error": self.message })
        } else {
            json!({ "error": self.message, "detail": self.detail })
        };
        (status, Json(body)).into_response()
    }
}
