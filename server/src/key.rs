//! The key of the page: it proves that a request comes from the user's browser.
//!
//! The network is open in the sandbox, so that what the agent runs reaches this server too. Without the key it could
//! accept its own work, open a session on any folder, or give itself more rights.

use std::fs;
use std::io;
use std::path::Path;

use axum::http::{HeaderMap, Uri};

/// The header that holds it.
const HEADER: &str = "x-fennec-key";
/// How many random bytes it is made of.
const BYTES: usize = 16;

/// The key, the same from one start to the next.
#[derive(Clone)]
pub struct Key(String);

impl Key {
    /// Reads the key of this file, or makes one.
    pub fn open(path: &Path) -> io::Result<Self> {
        match fs::read_to_string(path) {
            Ok(kept) if kept.trim().len() == 2 * BYTES => return Ok(Self(kept.trim().into())),
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let key = random()?;
        fs::write(path, &key)?;
        Ok(Self(key))
    }

    /// The key itself, for the address the user opens.
    pub fn text(&self) -> &str {
        &self.0
    }

    /// Whether a request has it: in its header or, for what a browser cannot give one to, in its address.
    pub fn opens(&self, headers: &HeaderMap, uri: &Uri) -> bool {
        let header = headers.get(HEADER).and_then(|value| value.to_str().ok());
        let query = uri.query().unwrap_or_default().split('&');
        let query = query.filter_map(|pair| pair.strip_prefix("key="));
        header.into_iter().chain(query).any(|given| given == self.0)
    }
}

/// Letters nobody can guess.
pub fn random() -> io::Result<String> {
    let mut bytes = [0; BYTES];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_kept_and_made_again_when_it_is_no_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("key");
        let key = Key::open(&path).unwrap();
        assert_eq!(key.text().len(), 32);
        assert_eq!(Key::open(&path).unwrap().text(), key.text());
        fs::write(&path, "").unwrap();
        let next = Key::open(&path).unwrap();
        assert!(next.text().len() == 32 && next.text() != key.text());
    }

    #[test]
    fn it_opens_from_the_header_or_from_the_address() {
        let key = Key("abc".into());
        let opens = |header: Option<&str>, uri: &str| {
            let mut headers = HeaderMap::new();
            if let Some(header) = header {
                headers.insert(HEADER, header.parse().unwrap());
            }
            key.opens(&headers, &uri.parse().unwrap())
        };
        assert!(opens(Some("abc"), "/api/mind") && opens(None, "/api/events?a=1&key=abc"));
        assert!(!opens(None, "/api/mind") && !opens(Some(""), "/api/mind?key="));
        assert!(!opens(Some("abcd"), "/api/mind?monkey=abc"));
    }
}
