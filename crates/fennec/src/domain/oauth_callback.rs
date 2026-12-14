//! The redirect URI of a registered MCP OAuth client, parsed. It keeps the
//! authorization code on this machine: only a loopback callback (localhost or
//! 127.0.0.1, with an explicit port) is accepted, never a remote or forged one.

/// The one refusal every malformed redirect URI gets.
const REFUSED: &str = "the OAuth redirect URI must look like http://localhost:9000/callback (localhost or 127.0.0.1, with a port)";

/// A loopback callback address: the port to listen on and the path to answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopbackCallback {
    pub port: u16,
    pub path: String,
}

impl LoopbackCallback {
    /// Parse a redirect URI: `http://` + host exactly `localhost` or
    /// `127.0.0.1` + `:` + an explicit port (ASCII digits, 1..=65535) + a path
    /// (an empty path means `/`). Anything else — https, another host,
    /// userinfo, a query, a fragment, whitespace or control characters — is
    /// refused with the one `REFUSED` text.
    pub fn parse(uri: &str) -> Result<LoopbackCallback, String> {
        if uri.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(REFUSED.to_string());
        }
        let Some(rest) = uri.strip_prefix("http://") else {
            return Err(REFUSED.to_string());
        };
        if rest.contains('@') || rest.contains('?') || rest.contains('#') {
            return Err(REFUSED.to_string());
        }
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        let Some((host, port)) = authority.split_once(':') else {
            return Err(REFUSED.to_string());
        };
        if host != "localhost" && host != "127.0.0.1" {
            return Err(REFUSED.to_string());
        }
        if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
            return Err(REFUSED.to_string());
        }
        let port: u16 = port.parse().map_err(|_| REFUSED.to_string())?;
        if port == 0 {
            return Err(REFUSED.to_string());
        }
        let path = if path.is_empty() {
            "/".to_string()
        } else {
            format!("/{path}")
        };
        Ok(LoopbackCallback { port, path })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_local_callback_with_a_port_is_accepted() {
        let accepted = [
            ("http://localhost:9000/callback", (9000, "/callback")),
            ("http://127.0.0.1:9000/callback", (9000, "/callback")),
            ("http://localhost:9000", (9000, "/")),
            ("http://127.0.0.1:1", (1, "/")),
            ("http://localhost:65535/cb", (65535, "/cb")),
        ];
        for (uri, (port, path)) in accepted {
            let callback =
                LoopbackCallback::parse(uri).unwrap_or_else(|e| panic!("{uri} should pass: {e}"));
            assert_eq!(callback.port, port, "{uri}");
            assert_eq!(callback.path, path, "{uri}");
        }

        let refused = [
            "http://localhost.evil.example:9000/cb",
            "http://localhost:9000@evil.example/cb",
            "http://127.0.0.1/cb",
            "https://localhost:9000/cb",
            "http://localhost:+9000/cb",
            "http://localhost:0/cb",
            "http://0.0.0.0:9000/cb",
            "http://localhost:9000/cb?x=1",
            "http://localhost:9000/cb#x",
            "http://user@localhost:9000/cb",
            "http://localhost:65536/cb",
            "http://localhost/cb",
            "http://localhost:9000/cb ",
            " http://localhost:9000/cb",
            "http://localhost:9000/cb\t",
            "ftp://localhost:9000/cb",
        ];
        for uri in refused {
            assert_eq!(LoopbackCallback::parse(uri).unwrap_err(), REFUSED, "{uri}");
        }
    }
}
