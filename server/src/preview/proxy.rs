//! Passes requests on to an app, which gets an address of its own: it works fully, but cannot use Fennec's API.

use axum::body::Body;
use axum::extract::Request;
use axum::http::header::{CONTENT_SECURITY_POLICY, SET_COOKIE, X_FRAME_OPTIONS};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::Response;
use hyper::client::conn::http1;
use hyper_util::rt::TokioIo;
use tokio::io::copy_bidirectional;
use tokio::net::TcpStream;

/// Where a cookie may be sent, as an app says it and as a page shown inside another needs it.
const COOKIE_SCOPE: [&str; 3] = ["samesite", "secure", "partitioned"];

/// Why a request did not go through.
pub type ProxyError = Box<dyn std::error::Error + Send + Sync>;

/// Passes one request on. Streams, uploads and WebSockets go through as they are.
pub async fn pass(upstream: TcpStream, mut request: Request) -> Result<Response, ProxyError> {
    let (mut sender, connection) = http1::handshake(TokioIo::new(upstream)).await?;
    tokio::spawn(connection.with_upgrades());
    let path = request
        .uri()
        .path_and_query()
        .map_or("/", |path| path.as_str());
    *request.uri_mut() = path.parse::<Uri>()?;
    let client = hyper::upgrade::on(&mut request);
    let mut response = sender.send_request(request).await?;
    if response.status() == StatusCode::SWITCHING_PROTOCOLS {
        let app = hyper::upgrade::on(&mut response);
        tokio::spawn(async move {
            if let (Ok(client), Ok(app)) = (client.await, app.await) {
                // An error only means that one side left.
                let _ = copy_bidirectional(&mut TokioIo::new(client), &mut TokioIo::new(app)).await;
            }
        });
    }
    let mut response = response.map(Body::new);
    frame(response.headers_mut());
    Ok(response)
}

/// Changes the headers that would keep an app from working inside Fennec's page.
fn frame(headers: &mut HeaderMap) {
    headers.remove(X_FRAME_OPTIONS);
    rewrite(headers, &CONTENT_SECURITY_POLICY, |policy| {
        let kept = |rule: &&str| {
            !rule
                .trim_start()
                .to_lowercase()
                .starts_with("frame-ancestors")
        };
        policy.split(';').filter(kept).collect::<Vec<_>>().join(";")
    });
    // A browser drops the other cookies of a page shown inside another site.
    rewrite(headers, &SET_COOKIE, |cookie| {
        let name = |part: &str| {
            part.split('=')
                .next()
                .unwrap_or_default()
                .trim()
                .to_lowercase()
        };
        let kept: Vec<&str> = cookie
            .split(';')
            .filter(|part| !COOKIE_SCOPE.contains(&name(part).as_str()))
            .collect();
        kept.join(";") + "; SameSite=None; Secure; Partitioned"
    });
}

/// Rewrites every value of a header. One that is not a text is left as it is.
fn rewrite(
    headers: &mut HeaderMap,
    name: &axum::http::HeaderName,
    change: impl Fn(&str) -> String,
) {
    let values: Vec<HeaderValue> = headers
        .get_all(name)
        .iter()
        .map(|value| {
            let changed = value
                .to_str()
                .ok()
                .and_then(|text| HeaderValue::from_str(&change(text)).ok());
            changed.unwrap_or_else(|| value.clone())
        })
        .collect();
    headers.remove(name);
    for value in values {
        headers.append(name.clone(), value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_let_the_app_live_in_a_frame() {
        let mut headers = HeaderMap::new();
        headers.insert(X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
        headers.insert(
            CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'self'; Frame-Ancestors 'none'; img-src *"),
        );
        headers.append(
            SET_COOKIE,
            HeaderValue::from_static("a=secure; Path=/; SameSite=Lax; Secure"),
        );
        headers.append(SET_COOKIE, HeaderValue::from_static("b=2"));
        frame(&mut headers);
        assert!(!headers.contains_key(X_FRAME_OPTIONS));
        assert_eq!(
            headers[CONTENT_SECURITY_POLICY],
            "default-src 'self'; img-src *"
        );
        let cookies: Vec<_> = headers.get_all(SET_COOKIE).iter().collect();
        let scope = "; SameSite=None; Secure; Partitioned";
        assert_eq!(
            cookies,
            [&format!("a=secure; Path=/{scope}"), &format!("b=2{scope}")]
        );
    }
}
