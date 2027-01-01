//! What a session is made of, for who wonders what fills the model.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use fennec_core::context::{Kind, Part, Piece};

use crate::session::entry::Entry;
use crate::session::history::{PICTURE_TOKENS, PICTURES_SENT, estimated, since_summary};
use crate::session::tokens::{self, Around};
use crate::session::{is_name, path, read};

/// What the model reads of a session, part by part. Read from outside the sandbox: only a real file is.
///
/// With a length, only that many bytes of it still hold: the user went back.
pub fn makeup(memory: &Path, id: &str, length: Option<u64>) -> Option<Vec<Part>> {
    if !is_name(id) {
        return None;
    }
    let mut log = tokens::read(&path(memory, id)).ok()?;
    if let Some(length) = length {
        let end = usize::try_from(length).unwrap_or(usize::MAX);
        log.truncate(log.floor_char_boundary(end));
    }
    Some(parts(&read(&log), tokens::around(memory, id)))
}

/// What is counted of a part.
#[derive(Debug, Default)]
struct Count {
    /// About its tokens.
    weight: usize,
    /// How many things there are.
    count: usize,
}

impl Count {
    /// Counts one more thing.
    fn add(&mut self, weight: usize) {
        self.weight += weight;
        self.count += 1;
    }
}

/// The parts of what the model reads, without the empty ones.
pub fn parts(entries: &[Entry], around: Around) -> Vec<Part> {
    let mut all: BTreeMap<Kind, Count> = BTreeMap::new();
    let mut tools: BTreeMap<&str, Count> = BTreeMap::new();
    let mut names: HashMap<&str, &str> = HashMap::new();
    // What the engine itself says is a rule too: it is not the user who speaks.
    let mut rules = usize::try_from(around.rules).unwrap_or(usize::MAX);
    let mut pictures = 0;
    for entry in since_summary(entries) {
        let mut add = |kind, text: &str| {
            if !text.is_empty() {
                all.entry(kind).or_default().add(estimated(text));
            }
        };
        match entry {
            Entry::Asked { text } => add(Kind::Messages, text),
            Entry::Nudged { text } => rules = rules.saturating_add(estimated(text)),
            Entry::Compacted { text } => add(Kind::Summary, text),
            Entry::Answered {
                text,
                thinking,
                calls,
                ..
            } => {
                add(Kind::Answers, text);
                add(Kind::Thoughts, thinking);
                for call in calls {
                    add(Kind::Calls, &call.arguments);
                    names.insert(&call.id, &call.name);
                }
            }
            Entry::Returned {
                call,
                text,
                picture,
            } => {
                add(Kind::Results, text);
                let name = names.get(call.as_str()).copied().unwrap_or("others");
                tools.entry(name).or_default().add(estimated(text));
                pictures += usize::from(picture.is_some());
            }
        }
    }
    let sent = pictures.min(PICTURES_SENT);
    if sent > 0 {
        let count = Count {
            weight: sent * PICTURE_TOKENS,
            count: sent,
        };
        all.insert(Kind::Pictures, count);
    }
    let mut parts: Vec<Part> = all
        .into_iter()
        .map(|(kind, Count { weight, count })| Part {
            kind,
            weight: weight as u64,
            count,
            pieces: match kind {
                Kind::Results => tools
                    .iter()
                    .map(|(name, count)| piece(name, count))
                    .collect(),
                _ => Vec::new(),
            },
        })
        .collect();
    let standing = [("rules", rules as u64), ("tools", around.tools)];
    // A session from before does not say it: better nothing than a wrong number.
    if around.total() > 0 {
        parts.push(Part {
            kind: Kind::Standing,
            weight: standing.iter().map(|(_, weight)| weight).sum(),
            count: 0,
            pieces: standing
                .map(|(name, weight)| Piece {
                    name: name.into(),
                    weight,
                    count: 0,
                })
                .into(),
        });
    }
    parts
}

/// What one tool gave back.
fn piece(name: &str, count: &Count) -> Piece {
    Piece {
        name: name.into(),
        weight: count.weight as u64,
        count: count.count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Call, Tokens};
    use crate::session::Session;
    use crate::session::entry::Picture;
    use crate::session::length;

    /// A text of this many tokens, as they are estimated.
    fn long(tokens: usize) -> String {
        "abc".repeat(tokens)
    }

    fn asked(tokens: usize) -> Entry {
        Entry::Asked { text: long(tokens) }
    }

    fn calls(id: &str, name: &str) -> Entry {
        Entry::Answered {
            text: long(2),
            thinking: long(7),
            calls: vec![Call {
                id: id.into(),
                name: name.into(),
                arguments: long(3),
            }],
            tokens: Tokens::default(),
        }
    }

    fn returned(call: &str, tokens: usize, seen: bool) -> Entry {
        Entry::Returned {
            call: call.into(),
            text: long(tokens),
            picture: seen.then(|| Picture {
                file: "p".into(),
                mime: "image/png".into(),
            }),
        }
    }

    /// The kind, the weight and the count of each part.
    fn sizes(parts: &[Part]) -> Vec<(Kind, u64, usize)> {
        parts
            .iter()
            .map(|part| (part.kind, part.weight, part.count))
            .collect()
    }

    #[test]
    fn each_thing_the_model_reads_is_in_its_part() {
        let log = [
            asked(5),
            calls("a", "read"),
            returned("a", 20, true),
            calls("b", "shell"),
            returned("b", 4, false),
            calls("c", "read"),
            returned("c", 10, false),
            Entry::Nudged { text: long(1) },
        ];
        let around = Around {
            rules: 30,
            tools: 60,
        };
        let parts = parts(&log, around);
        assert_eq!(
            sizes(&parts),
            [
                (Kind::Results, 34, 3),
                (Kind::Thoughts, 21, 3),
                (Kind::Answers, 6, 3),
                (Kind::Calls, 9, 3),
                (Kind::Pictures, PICTURE_TOKENS as u64, 1),
                (Kind::Messages, 5, 1),
                (Kind::Standing, 91, 0),
            ]
        );
        let pieces = |at: usize| -> Vec<(&str, u64, usize)> {
            let pieces = parts[at].pieces.iter();
            pieces
                .map(|one| (one.name.as_str(), one.weight, one.count))
                .collect()
        };
        assert_eq!(pieces(0), [("read", 30, 2), ("shell", 4, 1)]);
        assert_eq!(pieces(6), [("rules", 31, 0), ("tools", 60, 0)]);
    }

    #[test]
    fn only_what_is_sent_is_counted() {
        let mut log = vec![asked(9), Entry::Compacted { text: long(8) }];
        log.extend((0..9).map(|_| returned("gone", 1, true)));
        let parts = parts(&log, Around::default());
        assert_eq!(
            sizes(&parts),
            [
                (Kind::Results, 9, 9),
                (
                    Kind::Pictures,
                    (PICTURES_SENT * PICTURE_TOKENS) as u64,
                    PICTURES_SENT
                ),
                (Kind::Summary, 8, 1),
            ]
        );
        assert_eq!(parts[0].pieces[0].name, "others");
    }

    #[test]
    fn a_session_is_read_up_to_where_the_user_went_back() {
        let memory = tempfile::tempdir().unwrap();
        let mut session = Session::open(memory.path(), None, None).unwrap();
        session.append(asked(5)).unwrap();
        let one = length(memory.path(), Some(session.id()));
        session.append(asked(6)).unwrap();
        let around = Around { rules: 1, tools: 1 };
        session.count(Tokens::default(), around).unwrap();
        let of = |length| sizes(&makeup(memory.path(), session.id(), length).unwrap());
        let standing = (Kind::Standing, 2, 0);
        assert_eq!(of(None), [(Kind::Messages, 11, 2), standing]);
        assert_eq!(of(one), [(Kind::Messages, 5, 1), standing]);
    }

    #[test]
    fn what_is_not_a_log_is_not_read() {
        let memory = tempfile::tempdir().unwrap();
        Session::open(memory.path(), None, None).unwrap();
        let link = path(memory.path(), "s-link");
        std::os::unix::fs::symlink("/etc/passwd", link).unwrap();
        for id in ["s-link", "s-none", "../escape", ""] {
            assert_eq!(makeup(memory.path(), id, None), None, "{id}");
        }
    }
}
