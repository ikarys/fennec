//! The headers a user sets to open a server, as they are typed in the page.

use std::collections::BTreeMap;

use axum::http::{HeaderName, HeaderValue};
use serde::Deserialize;

use crate::error::{ApiError, Result};

/// A header to send with each request.
#[derive(Debug, Clone, Deserialize)]
pub struct Header {
    /// Its name.
    name: String,
    /// What it says.
    value: String,
}

/// Reads them. A value left empty is the one that is kept, which `before` gives by name. What could not be sent is
/// refused, without saying the value: it is a secret most of the time.
pub fn read(
    typed: Vec<Header>,
    before: impl Fn(&str) -> Option<String>,
) -> Result<BTreeMap<String, String>> {
    let mut read = BTreeMap::new();
    for Header { name, value } in typed {
        let (name, value) = (name.trim(), value.trim());
        if name.is_empty() && value.is_empty() {
            continue;
        }
        if name.is_empty() {
            return Err(ApiError::invalid("Give a name to each header"));
        }
        let value = match value {
            "" => before(name),
            value => Some(value.into()),
        };
        let value = value.ok_or_else(|| ApiError::invalid(format!("Give a value to {name}")))?;
        if HeaderName::try_from(name).is_err() || HeaderValue::from_str(&value).is_err() {
            return Err(ApiError::invalid(format!(
                "The header {name} cannot be sent: it has a character that is not allowed"
            )));
        }
        read.insert(name.into(), value);
    }
    if read.is_empty() {
        return Err(ApiError::invalid("Give at least one header"));
    }
    Ok(read)
}

/// The value of a header among the ones that are kept, whatever the case of its name.
pub fn kept(headers: &BTreeMap<String, String>, name: &str) -> Option<String> {
    let mut all = headers.iter();
    all.find(|(one, _)| one.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.clone())
}
