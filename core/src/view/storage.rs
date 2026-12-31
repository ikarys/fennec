//! What the sessions take on the disk, to make room.

use serde::Serialize;

use crate::conversation::Conversation;
use crate::text::{plural, weight};
use crate::view::care::{Care, loss};
use crate::view::entry::Project;

/// A session, with what it takes.
#[derive(Debug, Clone)]
pub struct Weighed {
    /// The session.
    pub session: Conversation,
    /// It was put away.
    pub archived: bool,
    /// Its bytes on the disk.
    pub bytes: u64,
    /// Those of the files as they were at each message.
    pub past: u64,
    /// Those of the copies of its folder.
    pub files: u64,
}

/// From this many bytes, a session says what takes the room.
const LARGE: u64 = 100 * 1024 * 1024;

/// All of them.
#[derive(Debug, PartialEq, Serialize)]
pub struct Storage {
    /// How many there are.
    pub count: String,
    /// How many were put away.
    pub archived: String,
    /// What they take together.
    pub size: String,
    /// The largest first.
    pub rows: Vec<Row>,
    /// What else takes room, "" for nothing.
    pub foot: String,
    /// What the last change could not do, "" for nothing.
    pub said: String,
}

/// One session.
#[derive(Debug, PartialEq, Serialize)]
pub struct Row {
    /// Its id.
    pub id: String,
    /// Its name.
    pub title: String,
    /// The last name of its folder.
    pub project: String,
    /// Its last change, in Unix seconds.
    pub updated: f64,
    /// It was put away.
    pub archived: bool,
    /// Why it can be neither put away nor deleted now, "" when it can.
    pub held: &'static str,
    /// What it takes.
    pub size: String,
    /// What takes the room, "" when it is small.
    pub why: String,
    /// The length of its bar, in hundredths of the longest one.
    pub width: u64,
}

/// What deleting some sessions does.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Toll {
    /// How many.
    pub count: String,
    /// What it frees: a file that another session holds too stays.
    pub size: String,
    /// What is lost, and what is not.
    pub loss: String,
}

impl Storage {
    /// The sessions, with what they take together, what the works of the factory take, and what is said of the last
    /// change.
    pub fn of(mut sessions: Vec<Weighed>, together: u64, works: u64, said: String) -> Self {
        sessions.sort_by(|a, b| {
            let newest = b.session.updated.total_cmp(&a.session.updated);
            b.bytes.cmp(&a.bytes).then(newest)
        });
        let most = sessions.first().map_or(1, |first| first.bytes.max(1));
        let archived = sessions.iter().filter(|one| one.archived).count();
        Self {
            count: plural(sessions.len(), "session"),
            archived: format!("{archived} archived"),
            size: weight(together),
            foot: if works == 0 {
                String::new()
            } else {
                let size = weight(works);
                format!("The works of the factory take {size} more. They are removed there.")
            },
            rows: sessions.iter().map(|one| Row::of(one, most)).collect(),
            said,
        }
    }
}

impl Row {
    /// The line of a session, beside the one that takes the most.
    fn of(one: &Weighed, most: u64) -> Self {
        let c = &one.session;
        Self {
            id: c.id.clone(),
            title: c.title.clone(),
            project: Project::of(c.source.as_deref()).label,
            updated: c.updated,
            archived: one.archived,
            held: Care::of(c, one.archived).held,
            size: weight(one.bytes),
            why: why(one),
            width: one.bytes.saturating_mul(100) / most,
        }
    }
}

/// What takes the room in a large session, the most first.
fn why(one: &Weighed) -> String {
    let mut parts = [
        (one.past, "earlier versions, to go back to a message"),
        (one.files, "copies of the folder"),
        (
            one.bytes.saturating_sub(one.past + one.files),
            "steps and pictures",
        ),
    ];
    if one.bytes < LARGE {
        return String::new();
    }
    parts.sort_by_key(|(bytes, _)| std::cmp::Reverse(*bytes));
    let told = parts.iter().filter(|(bytes, _)| *bytes >= LARGE / 10);
    let told = told.map(|(bytes, what)| format!("{} of {what}", weight(*bytes)));
    told.collect::<Vec<_>>().join("; ")
}

impl Toll {
    /// What goes with these sessions: the bytes that are freed, and the ones that stay for another session.
    pub fn of(sessions: &[Weighed], freed: u64, kept: u64) -> Self {
        let all: Vec<&Conversation> = sessions.iter().map(|one| &one.session).collect();
        Self {
            count: plural(sessions.len(), "session"),
            size: weight(freed),
            loss: if kept < LARGE / 100 {
                loss(&all)
            } else {
                let kept = weight(kept);
                format!(
                    "{} {kept} stay: another session holds them too.",
                    loss(&all)
                )
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::{Change, ChangeKind};

    const MB: u64 = 1024 * 1024;

    /// A session that takes this many megabytes.
    fn weighed(id: &str, size: u64, archived: bool) -> Weighed {
        let mut session = Conversation::new(id.into(), None, 1.0);
        session.source = Some("/h/shop".into());
        session.pending = vec![Change::new("x", ChangeKind::Added)];
        Weighed {
            session,
            archived,
            bytes: size * MB,
            past: size * MB * 9 / 10,
            files: size * MB / 10,
        }
    }

    #[test]
    fn the_largest_comes_first_and_the_others_are_beside_it() {
        let mut busy = weighed("b", 50, false);
        busy.session.busy = true;
        let all = vec![weighed("a", 1, true), busy, weighed("c", 200, false)];
        let view = Storage::of(all, 240 * MB, 3 * MB, String::new());
        assert_eq!(
            [&view.count, &view.archived, &view.size],
            ["3 sessions", "1 archived", "240 MB"]
        );
        let rows = view.rows.iter();
        let rows: Vec<_> = rows
            .map(|row| (row.id.as_str(), row.width, row.held.is_empty()))
            .collect();
        assert_eq!(rows, [("c", 100, true), ("b", 25, false), ("a", 0, true)]);
        assert_eq!(
            view.rows[0].why,
            "180 MB of earlier versions, to go back to a message; 20 MB of copies of the folder"
        );
        assert_eq!(view.rows[1].why, "");
        assert!(view.foot.contains("3.0 MB more"));
        assert_eq!(Storage::of(Vec::new(), 0, 0, String::new()).foot, "");
    }

    #[test]
    fn several_sessions_are_lost_with_all_their_files() {
        let sessions = [weighed("a", 1, true), weighed("b", 2, false)];
        let toll = Toll::of(&sessions, 3 * MB, 0);
        assert_eq!(
            toll,
            Toll {
                count: "2 sessions".into(),
                size: "3.0 MB".into(),
                loss: "All that was said in them goes, and 2 files the agent made: you did not accept them. \
                       It cannot be brought back. Your folders are not touched."
                    .into(),
            }
        );
        let toll = Toll::of(&sessions, 2 * MB, MB);
        assert_eq!(toll.size, "2.0 MB");
        assert!(
            toll.loss
                .ends_with("1.0 MB stay: another session holds them too.")
        );
    }
}
