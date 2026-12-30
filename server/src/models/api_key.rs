//! What opens a model server.

use std::fmt;

use serde::{Deserialize, Serialize};

/// An API key. It is written where the settings are, and nowhere else: neither the page nor the agent gets it.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ApiKey(String);

impl ApiKey {
    /// Reads one from what was typed, `Bearer` in front or not.
    pub fn typed(text: &str) -> Self {
        let text = text.trim();
        Self(text.strip_prefix("Bearer ").unwrap_or(text).trim().into())
    }

    /// There is none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The key itself, "" for none.
    pub fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.is_empty() { "no key" } else { "a key" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_taken_as_it_is_pasted_and_never_printed() {
        let key = ApiKey::typed(" Bearer sk-hush\n");
        assert_eq!(key.text(), "sk-hush");
        assert_eq!(format!("{key:?} {:?}", ApiKey::default()), "a key no key");
    }
}
