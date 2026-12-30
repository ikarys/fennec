//! The web client, held by the binary. A debug build reads it from the disk.

use axum::http::{Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

use crate::error::ApiError;

/// The built files of `fennec/web`.
#[derive(RustEmbed)]
#[folder = "../web/dist"]
#[allow_missing = true]
struct Client;

/// A file of the client.
pub async fn file(uri: Uri) -> Result<Response, ApiError> {
    let path = match uri.path().trim_start_matches('/') {
        "" => "index.html",
        path => path,
    };
    let file = Client::get(path).ok_or_else(|| ApiError::missing(missing(path)))?;
    // The names under `assets/` change with their content.
    let cache = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-store"
    };
    let kind = mime_guess::from_path(path).first_or_octet_stream();
    Ok((
        [
            (header::CONTENT_TYPE, kind.as_ref()),
            (header::CACHE_CONTROL, cache),
        ],
        file.data,
    )
        .into_response())
}

/// Why a file is not there.
fn missing(path: &str) -> &'static str {
    if path == "index.html" {
        "The page is not built yet: run `just web`"
    } else {
        "not found"
    }
}
