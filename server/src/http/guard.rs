//! Sorts requests by the address they were sent to: the tool, the files of a conversation, or its app.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::error::ApiError;
use crate::fennec::Fennec;
use crate::http::own;
use crate::workspace::folders::shown;

/// What the page may load: itself, and what a conversation made. Text written by an agent can then call nobody,
/// and a page it made cannot hold the tool in a frame.
const POLICY: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: http://*.localhost:*; \
     frame-src http://*.localhost:*; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

/// Where a request goes.
#[derive(Debug, PartialEq, Eq)]
enum Target {
    /// The page and its API.
    Tool,
    /// The files of this conversation.
    Files(String),
    /// The app of this conversation.
    App(String),
}

/// Sends each request where it belongs. Another site can neither read nor use the API.
pub async fn sort(State(app): State<Arc<Fennec>>, request: Request, next: Next) -> Response {
    let mut response = match target(request.headers(), app.config.port) {
        Ok(Target::Tool) => {
            // The page itself is for everyone: it is where the key is given.
            let shut = request.uri().path().starts_with("/api/")
                && !app.key.opens(request.headers(), request.uri());
            let mut response = if shut {
                stranger(&app).into_response()
            } else {
                next.run(request).await
            };
            let policy = HeaderValue::from_static(POLICY);
            response
                .headers_mut()
                .insert(header::CONTENT_SECURITY_POLICY, policy);
            response
        }
        Ok(Target::Files(id)) => own::file(app, id, request).await.into_response(),
        // It sets its own headers.
        Ok(Target::App(id)) => return own::app(app, id, request).await.into_response(),
        Err(refusal) => refusal.into_response(),
    };
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    response
}

/// What a browser without the key is told.
fn stranger(app: &Fennec) -> ApiError {
    let kept = shown(&app.config.data.join("key"), &app.config.home);
    ApiError::new(
        401,
        format!(
            "Fennec does not know this browser. Open the address it printed when it started, or paste the key kept in `{kept}`"
        ),
    )
}

/// Reads the address a request was sent to, and the site it comes from.
fn target(headers: &HeaderMap, port: u16) -> Result<Target, ApiError> {
    let text = |name| {
        headers
            .get(name)
            .and_then(|value: &HeaderValue| value.to_str().ok())
    };
    let host = text(header::HOST).unwrap_or_default();
    let tool = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    if let Some(name) = host.strip_suffix(&format!(".localhost:{port}")) {
        let (own, id) = name
            .strip_prefix("app-")
            .map_or((false, name), |id| (true, id));
        if id.len() == 8
            && id
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        {
            let id = format!("c_{id}");
            return Ok(if own {
                Target::App(id)
            } else {
                Target::Files(id)
            });
        }
    }
    if !tool.iter().any(|tool| tool == host) {
        return Err(ApiError::new(403, "bad Host header"));
    }
    match headers
        .contains_key(header::ORIGIN)
        .then(|| text(header::ORIGIN).unwrap_or_default())
    {
        Some(origin)
            if !tool
                .iter()
                .any(|tool| origin.strip_prefix("http://") == Some(tool)) =>
        {
            Err(ApiError::new(403, "bad Origin header"))
        }
        _ => Ok(Target::Tool),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(host: &str, origin: Option<&str>) -> Result<Target, u16> {
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, host.parse().unwrap());
        if let Some(origin) = origin {
            headers.insert(header::ORIGIN, origin.parse().unwrap());
        }
        target(&headers, 4780).map_err(|error| error.status)
    }

    #[test]
    fn each_address_goes_where_it_belongs() {
        assert_eq!(sorted("localhost:4780", None), Ok(Target::Tool));
        assert_eq!(
            sorted("127.0.0.1:4780", Some("http://localhost:4780")),
            Ok(Target::Tool)
        );
        assert_eq!(
            sorted("0a1b2c3d.localhost:4780", None),
            Ok(Target::Files("c_0a1b2c3d".into()))
        );
        assert_eq!(
            sorted("app-0a1b2c3d.localhost:4780", Some("http://x")),
            Ok(Target::App("c_0a1b2c3d".into()))
        );
    }

    #[test]
    fn foreign_addresses_and_sites_are_refused() {
        for host in [
            "evil.example",
            "localhost:1",
            "x.localhost:4780",
            "app-app-0a1b2c3d.localhost:4780",
        ] {
            assert_eq!(sorted(host, None), Err(403), "{host}");
        }
        for origin in [
            "https://evil.example",
            "http://0a1b2c3d.localhost:4780",
            "null",
            "http://localhost:47800",
        ] {
            assert_eq!(sorted("localhost:4780", Some(origin)), Err(403), "{origin}");
        }
    }
}
