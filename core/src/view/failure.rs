//! What went wrong, in words for the user, with what a program said of it kept apart.

use serde::Serialize;

use crate::text::capital;

/// How the reason starts when no plan could be written.
pub const NO_PLAN: &str = "Could not prepare a frame: ";

/// Longest words of a server that are worth a place in the sentence. Past it, it is a page or a dump.
const WORDS: usize = 160;

/// Something that went wrong.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Failure {
    /// What the user reads.
    pub said: String,
    /// What the program said, "" when the sentence holds it all.
    pub detail: String,
}

impl Failure {
    /// Reads it from what the log holds. Words that are not known are shown as they are: nothing is hidden.
    pub fn read(raw: &str) -> Self {
        if let Some(why) = raw.strip_prefix(NO_PLAN) {
            return Self::new("The agent wrote no plan that can be read.", why);
        }
        if raw == "Framing was interrupted by a restart." {
            return Self::new("The plan was interrupted by a restart.", "");
        }
        if let Some(why) = raw.strip_prefix("Error: ") {
            let (said, detail) = why.split_once('\n').unwrap_or((why, ""));
            return Self::new(capital(said), detail);
        }
        let engine = ["Engine error: ", "Mission error: "];
        match engine.iter().find_map(|start| raw.strip_prefix(start)) {
            Some(why) => Self::of_model(why).unwrap_or_else(|| Self::new(capital(why), "")),
            None => Self::new(raw, ""),
        }
    }

    /// What a model server answered in place of a reply, `None` when it is something else.
    fn of_model(why: &str) -> Option<Self> {
        if why.to_lowercase().contains("connection refused") {
            return Some(Self::new("The model server does not answer.", why));
        }
        let (status, words) = why.strip_prefix("LLM HTTP ")?.split_once(": ")?;
        let code: u16 = status.get(..3)?.parse().ok()?;
        let said = match code {
            401 | 403 => "The model server refused the key",
            404 => "The model server does not know this model or this address",
            408 | 429 => "The model server is too busy",
            400..=499 => "The model server refused the request",
            _ => "The model server broke down",
        };
        let words = words.trim().trim_end_matches('.');
        let short = !words.is_empty() && words.len() <= WORDS && !words.contains(['\n', '<', '{']);
        let said = if short {
            format!("{said}: {words}.")
        } else {
            format!("{said}.")
        };
        Some(Self::new(said, why))
    }

    /// A sentence and what is behind it.
    fn new(said: impl Into<String>, detail: &str) -> Self {
        Self {
            said: said.into(),
            detail: detail.trim().into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_model_server_says_becomes_a_sentence() {
        for (raw, said) in [
            (
                "LLM HTTP 500 Internal Server Error: out of memory",
                "The model server broke down: out of memory.",
            ),
            (
                "LLM HTTP 502 Bad Gateway: <html>\n<body>nginx</body>",
                "The model server broke down.",
            ),
            (
                "LLM HTTP 401 Unauthorized: ",
                "The model server refused the key.",
            ),
            (
                "LLM HTTP 429 Too Many Requests: wait 3 s.",
                "The model server is too busy: wait 3 s.",
            ),
            (
                "io: Connection refused",
                "The model server does not answer.",
            ),
        ] {
            let found = Failure::read(&format!("Engine error: {raw}"));
            assert_eq!(
                (found.said.as_str(), found.detail.as_str()),
                (said, raw.trim())
            );
        }
    }

    #[test]
    fn a_plan_that_cannot_be_read_keeps_why_apart() {
        let found = Failure::read(&format!("{NO_PLAN}no JSON object in reply"));
        assert_eq!(found.said, "The agent wrote no plan that can be read.");
        assert_eq!(found.detail, "no JSON object in reply");
    }

    #[test]
    fn unknown_words_are_all_shown() {
        for (raw, said) in [
            (
                "Engine error: you are out of credit",
                "You are out of credit",
            ),
            ("Engine error: LLM HTTP é", "LLM HTTP é"),
            (
                "Git refused the commit.\nhook: no",
                "Git refused the commit.\nhook: no",
            ),
            ("", ""),
        ] {
            assert_eq!(Failure::read(raw), Failure::new(said, ""));
        }
        assert_eq!(
            Failure::read("Error: that did not work\nos error 30"),
            Failure::new("That did not work", "os error 30")
        );
    }
}
