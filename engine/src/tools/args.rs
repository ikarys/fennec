//! What a tool is given. Local models get names and types slightly wrong: what is meant is accepted.

use serde_json::{Map, Value};

/// What says best what a tool is used on, by order of interest.
const SUBJECTS: [&str; 6] = ["command", "path", "pattern", "query", "url", "prompt"];
/// Other names models give to an argument.
const ALIASES: [(&str, &[&str]); 5] = [
    (
        "path",
        &["file_path", "filePath", "file", "filename", "notebook_path"],
    ),
    ("old", &["old_string", "oldString", "old_text"]),
    ("new", &["new_string", "newString", "new_text"]),
    ("all", &["replace_all", "replaceAll"]),
    ("command", &["cmd"]),
];

/// The arguments of a call.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Args(Map<String, Value>);

impl From<Map<String, Value>> for Args {
    fn from(map: Map<String, Value>) -> Self {
        Self(map)
    }
}

impl Args {
    /// A text that must be there.
    pub fn text(&self, name: &str) -> Result<&str, String> {
        self.maybe_text(name)
            .ok_or_else(|| format!("`{name}` is missing: it must be a text."))
    }

    /// A text that may be there.
    pub fn maybe_text(&self, name: &str) -> Option<&str> {
        self.get(name)?.as_str()
    }

    /// A count that may be there, even written as a text.
    pub fn count(&self, name: &str) -> Option<usize> {
        let value = self.get(name)?;
        let number = value
            .as_f64()
            .or_else(|| value.as_str()?.trim().parse().ok())?;
        // A cast stops at the limits: a negative count is 0.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(number as usize)
    }

    /// Whether something is asked, even written as a text.
    pub fn is_set(&self, name: &str) -> bool {
        match self.get(name) {
            Some(Value::Bool(set)) => *set,
            Some(Value::String(text)) => text.eq_ignore_ascii_case("true"),
            _ => false,
        }
    }

    /// What the tool is used on.
    pub fn subject(&self) -> &str {
        let mut texts = SUBJECTS.iter().filter_map(|name| self.maybe_text(name));
        let subject = texts.find(|text| !text.trim().is_empty());
        subject.unwrap_or_default().trim()
    }

    /// All of it, as it was given.
    pub fn all(&self) -> &Map<String, Value> {
        &self.0
    }

    /// An argument, by its name or by another one models use.
    fn get(&self, name: &str) -> Option<&Value> {
        let others = ALIASES.iter().find(|(known, _)| *known == name);
        let others = others.map_or(&[][..], |(_, others)| others);
        [name]
            .iter()
            .chain(others)
            .find_map(|name| self.0.get(*name))
            .filter(|value| !value.is_null())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn args(value: Value) -> Args {
        serde_json::from_value::<Map<_, _>>(value).unwrap().into()
    }

    #[test]
    fn what_is_meant_is_accepted() {
        let args = args(
            json!({ "filePath": "a.rs", "offset": "12", "limit": 3.0, "replace_all": "True" }),
        );
        assert_eq!(args.text("path"), Ok("a.rs"));
        assert_eq!(args.count("offset"), Some(12));
        assert_eq!(args.count("limit"), Some(3));
        assert!(args.is_set("all"));
    }

    #[test]
    fn what_is_missing_is_named() {
        let args = args(json!({ "path": null, "all": 1 }));
        assert!(args.text("path").unwrap_err().contains("`path`"));
        assert_eq!(args.count("limit"), None);
        assert!(!args.is_set("all"));
    }

    #[test]
    fn the_subject_is_what_matters_most() {
        let shell = args(json!({ "path": "/work", "command": "\n  cargo test\nls" }));
        assert_eq!(shell.subject(), "cargo test\nls");
        assert_eq!(args(json!({ "content": "x" })).subject(), "");
    }
}
