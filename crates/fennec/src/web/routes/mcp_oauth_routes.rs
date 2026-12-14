//! Thin HTTP routes for MCP OAuth: start the flow and render the browser
//! callback page. The flow logic lives in `crate::mcp::oauth`.

use crate::config::Settings;
use crate::domain::mcp::McpServer;
use crate::domain::oauth_callback::LoopbackCallback;
use crate::mcp::oauth::{Started, Vault};
use crate::web::App;
use crate::web::http::HttpError;
use crate::web::http::{Request, error, send, send_json};
use crate::web::jobs::oauth_listener;
use serde_json::json;
use std::net::TcpStream;

/// `POST /api/settings/mcp/authorize`: return the URL the human opens.
pub(crate) fn authorize(app: &App, req: &Request, stream: &mut TcpStream) -> Result<(), HttpError> {
    let body = req.json()?;
    let name = body["name"].as_str().unwrap_or("").to_string();
    if name.is_empty() {
        return error(stream, 400, "name is empty");
    }
    let store = app.store()?;
    let prefs = store.preferences()?;
    let Some(server) = prefs.mcp.iter().find(|server| server.name == name) else {
        return error(stream, 404, "no such mcp server");
    };
    if server.transport != crate::domain::mcp::McpTransport::Http {
        return error(stream, 400, "only an http server uses OAuth");
    }
    let url = start_sign_in(app, server)?;
    send_json(stream, 200, &json!({ "url": url }))
}

/// The URL the human opens. A registered client names its own loopback
/// callback: fennec listens on it for the sign-in. Without one, the default
/// callback on this server.
fn start_sign_in(app: &App, server: &McpServer) -> Result<String, HttpError> {
    let registered = server
        .oauth
        .as_ref()
        .and_then(|oauth| oauth.redirect_uri.as_deref())
        .map(str::trim)
        .filter(|redirect| !redirect.is_empty());
    match registered {
        Some(redirect) => start_on_registered_callback(app, server, redirect),
        None => {
            let redirect = format!("http://127.0.0.1:{}/api/mcp/oauth/callback", app.port);
            let Started { url, .. } = crate::mcp::oauth::begin(server, &redirect)
                .map_err(|message| HttpError::new(502, message))?;
            Ok(url)
        }
    }
}

/// The sign-in on a registered client's callback: listen on it, start the flow,
/// and answer the one callback that carries the expected state.
fn start_on_registered_callback(
    app: &App,
    server: &McpServer,
    redirect: &str,
) -> Result<String, HttpError> {
    let callback =
        LoopbackCallback::parse(redirect).map_err(|problem| HttpError::new(400, problem))?;
    let listener =
        oauth_listener::open(&callback).map_err(|message| HttpError::new(502, message))?;
    let Started { url, state } = crate::mcp::oauth::begin(server, redirect)
        .map_err(|message| HttpError::new(502, message))?;
    let settings = app.settings.clone();
    let answer = move |req: &Request, stream: &mut TcpStream| {
        let _ = callback_page(&settings, req, stream);
    };
    oauth_listener::start(
        listener,
        callback,
        state,
        oauth_listener::SIGN_IN_WAIT,
        answer,
    )
    .map_err(|message| HttpError::new(502, message))?;
    Ok(url)
}

/// The callback page body, shared by the route and the sign-in listener.
fn callback_page(
    settings: &Settings,
    req: &Request,
    stream: &mut TcpStream,
) -> Result<(), HttpError> {
    let state = req.query_param("state").unwrap_or_default();
    if state.is_empty() {
        return html_page(stream, 400, "fennec: OAuth failed: missing state");
    }
    // ponytail: a refused consent leaves its pending entry in memory until restart.
    if let Some(error) = req.query_param("error") {
        return html_page(
            stream,
            400,
            &format!("fennec: OAuth failed: {}", html_escape(&error)),
        );
    }
    let code = req.query_param("code").unwrap_or_default();
    if code.is_empty() {
        return html_page(stream, 400, "fennec: OAuth failed: missing code");
    }
    match crate::mcp::oauth::finish(&state, &code, &Vault::for_settings(settings)) {
        Ok(server) => html_page(
            stream,
            200,
            &format!(
                "fennec: {} is connected ({} tools). You can close this tab.",
                html_escape(&server.name),
                server.cached_tools.len()
            ),
        ),
        Err(message) => html_page(
            stream,
            502,
            &format!("fennec: OAuth failed: {}", html_escape(&message)),
        ),
    }
}

/// `GET /api/mcp/oauth/callback`: the browser lands here after authorization.
pub(crate) fn callback(app: &App, req: &Request, stream: &mut TcpStream) -> Result<(), HttpError> {
    callback_page(&app.settings, req, stream)
}

fn html_page(stream: &mut TcpStream, status: u16, body: &str) -> Result<(), HttpError> {
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"></head><body><p>{body}</p></body></html>"
    );
    send(stream, status, "text/html; charset=utf-8", html.as_bytes())
}

fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}
