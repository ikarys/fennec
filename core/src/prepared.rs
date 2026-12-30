//! A session that another one prepared: a request and what goes with it. The user has not started it yet.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::conversation::Conversation;
use crate::reply;
use crate::text::{plural, shorten};

/// Longest name.
const TITLE_WIDTH: usize = 90;
/// Most facts taken along: they are read before the start.
const FACTS: usize = 6;
/// Files named among them.
const NAMED: usize = 3;

/// What a session starts from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prepared {
    /// Its name.
    pub title: String,
    /// What to do, as the user would say it.
    pub request: String,
    /// What the other session learned that matters for it.
    pub knows: Vec<String>,
    /// The session that prepared it.
    pub from: String,
    /// Its name then.
    pub from_title: String,
    /// The user asked for it beside that session, not under it.
    pub apart: bool,
}

impl Prepared {
    /// Reads what the agent of `from` wrote under `session`. Nothing without a name nor a request.
    ///
    /// The user writes the request themselves when they did not say what the session is for.
    pub fn read(raw: &Map<String, Value>, from: &Conversation) -> Option<Self> {
        let session = raw.get("session")?.as_object()?;
        let request = reply::text(session, "request").trim().to_owned();
        let title = shorten(reply::text(session, "title").trim(), TITLE_WIDTH);
        if request.is_empty() && title.is_empty() {
            return None;
        }
        let mut knows = reply::texts(session, "knows");
        knows.retain(|fact| !fact.trim().is_empty());
        knows.truncate(FACTS);
        knows.extend(not_there_yet(from));
        Some(Self {
            title: if title.is_empty() {
                shorten(&request, TITLE_WIDTH)
            } else {
                title
            },
            request,
            knows,
            from: from.id.clone(),
            from_title: from.title.clone(),
            apart: session.get("beside") == Some(&Value::Bool(true)),
        })
    }

    /// The first message of the session.
    pub fn opening(&self) -> String {
        if self.knows.is_empty() {
            return self.request.clone();
        }
        let facts: Vec<String> = self.knows.iter().map(|fact| format!("- {fact}")).collect();
        format!(
            "{}\n\nFrom the session \"{}\":\n{}",
            self.request,
            self.from_title,
            facts.join("\n")
        )
    }
}

/// The files of a session that wait are not in the folder: another session cannot see them.
fn not_there_yet(from: &Conversation) -> Option<String> {
    let count = from.pending.len();
    let mut names: Vec<&str> = from.pending.iter().map(|file| file.path.as_str()).collect();
    names.truncate(NAMED);
    let more = if count > NAMED { ", …" } else { "" };
    (count > 0).then(|| {
        format!(
            "The changes to {} are not accepted yet, so they are not in this folder: {}{more}",
            plural(count, "file"),
            names.join(", ")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::{Change, ChangeKind};

    fn read(reply: &str, from: &Conversation) -> Option<Prepared> {
        Prepared::read(&reply::object(reply).unwrap(), from)
    }

    #[test]
    fn a_session_is_read_with_where_it_comes_from() {
        let mut from = Conversation::new("c_1".into(), None, 1.0);
        from.title = "The shop".into();
        let reply = r#"{"session": {"title": "Loyalty card", "request": " Add a card ", "knows": ["Prices are in euros", " ", 3]}}"#;
        let session = read(reply, &from).unwrap();
        assert_eq!(
            (session.title.as_str(), session.request.as_str()),
            ("Loyalty card", "Add a card")
        );
        assert_eq!((session.from.as_str(), session.apart), ("c_1", false));
        assert_eq!(
            session.opening(),
            "Add a card\n\nFrom the session \"The shop\":\n- Prices are in euros"
        );
    }

    #[test]
    fn a_session_needs_a_name_or_a_request() {
        let from = Conversation::default();
        for nothing in [
            r#"{"session": {"title": " ", "knows": ["x"]}}"#,
            r#"{"session": "x"}"#,
            r#"{"a": 1}"#,
        ] {
            assert_eq!(read(nothing, &from), None);
        }
        let bare = read(r#"{"session": {"request": "Add a card"}}"#, &from).unwrap();
        assert_eq!(
            (bare.title.as_str(), bare.opening()),
            ("Add a card", "Add a card".into())
        );
        let open = read(r#"{"session": {"title": "New session"}}"#, &from).unwrap();
        assert_eq!(
            (open.title.as_str(), open.request.as_str()),
            ("New session", "")
        );
        let apart = read(r#"{"session": {"request": "x", "beside": true}}"#, &from);
        assert!(apart.unwrap().apart);
    }

    #[test]
    fn the_files_it_will_not_find_are_said() {
        let file = |name: &str| Change::new(name, ChangeKind::Added);
        let mut from = Conversation {
            pending: vec![file("a")],
            ..Conversation::default()
        };
        let request = r#"{"session": {"request": "x"}}"#;
        assert_eq!(
            read(request, &from).unwrap().knows,
            ["The changes to 1 file are not accepted yet, so they are not in this folder: a"]
        );
        from.pending = ["a", "b", "c", "d"].map(file).into();
        assert!(read(request, &from).unwrap().knows[0].ends_with("a, b, c, …"));
    }
}
