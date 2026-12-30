//! What a conversation made, each on an address of its own: its pages work fully but cannot use the API.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::{Method, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use percent_encoding::percent_decode_str;
use tokio::net::TcpStream;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::http::blocking;
use crate::preview::app::App;
use crate::preview::{pages, proxy};

/// A file of the agent's copy.
pub async fn file(app: Arc<Fennec>, id: String, request: Request) -> Result<Response> {
    if request.method() != Method::GET {
        return Err(ApiError::new(405, "method not allowed"));
    }
    let path = percent_decode_str(request.uri().path())
        .decode_utf8_lossy()
        .into_owned();
    let (kind, bytes) = blocking(app, move |app| {
        app.store.get(&id)?;
        let found = pages::find(&app.store.copies(&id).work(), &path)?;
        Ok((
            mime_guess::from_path(&found).first_or_octet_stream(),
            std::fs::read(found)?,
        ))
    })
    .await?;
    let text = kind.type_() == "text" || matches!(kind.subtype().as_str(), "javascript" | "json");
    let kind = if text {
        format!("{}; charset=utf-8", kind.essence_str())
    } else {
        kind.to_string()
    };
    Ok(([(header::CONTENT_TYPE, kind)], bytes).into_response())
}

/// The app, or where its start stands.
pub async fn app(fennec: Arc<Fennec>, id: String, request: Request) -> Result<Response> {
    let mode = request.headers().get("sec-fetch-mode");
    let opening = mode.is_none_or(|mode| mode == "navigate");
    let app = blocking(fennec, move |fennec| fennec.apps.get(fennec, &id, opening)).await?;
    if app.is_alive()
        && let Ok(upstream) = TcpStream::connect(("localhost", app.port)).await
    {
        return proxy::pass(upstream, request)
            .await
            .map_err(|error| ApiError::new(502, error.to_string()));
    }
    Ok((
        StatusCode::SERVICE_UNAVAILABLE,
        Html(waiting(&app, opening)),
    )
        .into_response())
}

/// The page shown while an app starts, and after it ended.
fn waiting(app: &App, opening: bool) -> String {
    let starting = app.is_alive();
    if !starting && opening {
        app.tell();
    }
    let (refresh, says) = if starting {
        ("<meta http-equiv=refresh content=1>", "Starting the app…")
    } else {
        (
            "",
            "The app stopped. Reload to try again, or tell the agent.",
        )
    };
    let output = app.output().replace('&', "&amp;").replace('<', "&lt;");
    format!(
        "<!doctype html><meta charset=utf-8>{refresh}<title>{says}</title><style>body{{font:16px system-ui;margin:2rem}}\
         pre{{white-space:pre-wrap;font-size:13px}}</style><p>{says}</p><pre>{output}</pre>"
    )
}
