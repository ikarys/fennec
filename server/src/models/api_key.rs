//! What opens a model server.

use std::collections::BTreeMap;
use std::fmt;

use axum::http::header::{AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, HOST, TRANSFER_ENCODING};
use axum::http::{HeaderMap, HeaderName, HeaderValue};
use fennec_core::view::mcp::By;
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, Result};
use crate::typed_headers::{self, Header};

/// The ones that say what a request is: Fennec sets them.
const OURS: [HeaderName; 4] = [CONTENT_LENGTH, CONTENT_TYPE, HOST, TRANSFER_ENCODING];

/// An API key, and how it is sent. It is written where the settings are, and nowhere else: neither the page nor the agent
/// gets it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ApiKey {
    /// The way of most servers: `Authorization: Bearer` and the key. "" for none.
    Bearer(String),
    /// In headers of the user's choice, by name, and nothing else.
    Headers(BTreeMap<String, String>),
}

impl ApiKey {
    /// Reads one from what was typed, `Bearer` in front or not.
    pub fn typed(text: &str) -> Self {
        let text = text.trim();
        Self::Bearer(text.strip_prefix("Bearer ").unwrap_or(text).trim().into())
    }

    /// Reads the headers that were typed. A value left empty is the one this already has.
    pub fn in_headers(&self, typed: Vec<Header>) -> Result<Self> {
        let read = typed_headers::read(typed, |name| match self {
            Self::Headers(headers) => typed_headers::kept(headers, name),
            Self::Bearer(_) => None,
        })?;
        let ours = |name: &&String| {
            OURS.iter()
                .any(|one| name.eq_ignore_ascii_case(one.as_str()))
        };
        if let Some(name) = read.keys().find(ours) {
            return Err(ApiError::invalid(format!("Fennec sets {name} itself")));
        }
        Ok(Self::Headers(read))
    }

    /// There is none.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Bearer(key) => key.is_empty(),
            Self::Headers(headers) => headers.is_empty(),
        }
    }

    /// What goes with each request. What cannot be sent is left out: the server then says that it is not let in.
    pub fn sent(&self) -> HeaderMap {
        let header = |name: &str, value: &str| {
            let mut value = HeaderValue::from_str(value).ok()?;
            value.set_sensitive(true);
            Some((HeaderName::try_from(name).ok()?, value))
        };
        match self {
            Self::Bearer(key) if key.is_empty() => HeaderMap::new(),
            Self::Bearer(key) => header(AUTHORIZATION.as_str(), &format!("Bearer {key}"))
                .into_iter()
                .collect(),
            Self::Headers(headers) => headers
                .iter()
                .filter_map(|(name, value)| header(name, value))
                .collect(),
        }
    }

    /// Which way it opens a server, and the names of its headers: all the page is told.
    pub fn told(&self) -> (By, Vec<String>) {
        match self {
            _ if self.is_empty() => (By::Nothing, Vec::new()),
            Self::Bearer(_) => (By::Key, Vec::new()),
            Self::Headers(headers) => (By::Headers, headers.keys().cloned().collect()),
        }
    }
}

impl Default for ApiKey {
    fn default() -> Self {
        Self::Bearer(String::new())
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.is_empty() { "no key" } else { "a key" })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, from_value, json, to_value};

    use super::*;

    /// Headers, as the page sends them.
    fn typed(pairs: &[(&str, &str)]) -> Vec<Header> {
        let pairs = pairs.iter();
        let sent: Vec<Value> = pairs
            .map(|(name, value)| json!({ "name": name, "value": value }))
            .collect();
        from_value(json!(sent)).unwrap()
    }

    fn in_headers(pairs: &[(&str, &str)]) -> Result<ApiKey> {
        ApiKey::default().in_headers(typed(pairs))
    }

    #[test]
    fn a_key_is_taken_as_it_is_pasted_and_never_printed() {
        let key = ApiKey::typed(" Bearer sk-hush\n");
        assert_eq!(key.sent()["authorization"], "Bearer sk-hush");
        assert_eq!(format!("{key:?} {:?}", ApiKey::default()), "a key no key");
        assert!(ApiKey::default().sent().is_empty());
    }

    #[test]
    fn headers_take_the_place_of_the_usual_one_and_are_never_printed() {
        let key = in_headers(&[("x-litellm-api-key", " sk-hush "), ("X-Team", "a")]).unwrap();
        let sent = key.sent();
        assert_eq!(sent["x-litellm-api-key"], "sk-hush");
        assert_eq!((sent.len(), sent.get("authorization")), (2, None));
        assert!(!format!("{key:?} {sent:?}").contains("hush"));
    }

    #[test]
    fn a_header_left_empty_stays_and_one_taken_out_goes() {
        let old = in_headers(&[("A", "1"), ("B", "2")]).unwrap();
        let new = old.in_headers(typed(&[("a", ""), ("C", "3")])).unwrap();
        assert_eq!(new, in_headers(&[("a", "1"), ("C", "3")]).unwrap());
        assert!(
            ApiKey::typed("hush")
                .in_headers(typed(&[("A", "")]))
                .is_err()
        );
    }

    #[test]
    fn what_cannot_be_sent_is_refused_without_saying_it() {
        for pairs in [
            [("", "hush")],
            [("X Key", "hush")],
            [("X-Key", "hush\r\nX-Other: a")],
            [("Content-Type", "hush")],
            [("host", "hush")],
            [("", "")],
        ] {
            let why = in_headers(&pairs).unwrap_err().message;
            assert!(!why.contains("hush"), "{why}");
        }
    }

    #[test]
    fn what_was_kept_before_there_were_headers_is_still_read() {
        let read = |kept: Value| from_value::<ApiKey>(kept).unwrap();
        assert_eq!(read(json!("hush")), ApiKey::typed("hush"));
        let headers = in_headers(&[("A", "1")]).unwrap();
        assert_eq!(read(to_value(&headers).unwrap()), headers);
    }
}
