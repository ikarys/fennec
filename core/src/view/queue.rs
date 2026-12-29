//! The queue: every conversation, grouped by what it asks of the user.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use serde::Serialize;

use crate::conversation::{Conversation, Phase};
use crate::text::plural;
use crate::view::standing::{Bucket, Standing};

/// Key of the conversations that work in no folder.
pub const NO_FOLDER: &str = "none";

/// The whole queue, for one project or for all.
#[derive(Debug, Serialize)]
pub struct Queue {
    /// The projects, by name, the ones without a folder last. Whatever the filter.
    pub projects: Vec<Project>,
    /// The groups that hold something.
    pub groups: Vec<Group>,
    /// How many wait for the user, in words. Whatever the filter.
    pub summary: String,
    /// The one being worked on. Whatever the filter.
    pub running: Option<Entry>,
}

/// A folder conversations work in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    /// The folder, or `NO_FOLDER`.
    pub key: String,
    /// The folder a new request of this project works in, "" for none.
    pub folder: String,
    /// Its last name.
    pub label: String,
    /// Conversations that wait for the user.
    pub needs: usize,
}

impl Project {
    /// The project of a conversation.
    pub fn of(source: Option<&str>) -> Self {
        let label = source
            .and_then(|path| path.trim_end_matches('/').rsplit('/').next())
            .unwrap_or("No folder");
        Self {
            key: source.unwrap_or(NO_FOLDER).into(),
            folder: source.unwrap_or_default().into(),
            label: label.into(),
            needs: 0,
        }
    }
}

/// Conversations that ask the same of the user.
#[derive(Debug, Serialize)]
pub struct Group {
    /// Which one.
    pub bucket: Bucket,
    /// Its heading.
    pub label: &'static str,
    /// The most pressing first.
    pub items: Vec<Entry>,
}

/// One line of the queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// Its conversation.
    pub id: String,
    /// Its name.
    pub title: String,
    /// Name of its project.
    pub project: String,
    /// Where it stands.
    pub standing: Standing,
    /// What it waits for, "" when it waits for nothing.
    pub hint: String,
    /// Tasks done, as "2/5"; "" without tasks.
    pub count: String,
    /// What it holds, in one line.
    pub meta: String,
    /// Last change, in whole seconds.
    pub updated: u64,
}

impl Queue {
    /// Builds the queue. `project` keeps the groups of a single project.
    pub fn of(conversations: &[Conversation], project: Option<&str>) -> Self {
        let mut sorted: Vec<(&Conversation, Entry)> =
            conversations.iter().map(|c| (c, Entry::of(c))).collect();
        sorted.sort_by_key(|(c, entry)| (urgency(c.phase), Reverse(entry.updated)));
        let within = |bucket: Bucket, key: Option<&str>| {
            let kept = sorted.iter().filter(move |(c, entry)| {
                entry.standing.bucket == bucket && key.is_none_or(|key| key == key_of(c))
            });
            kept.map(|(_, entry)| entry.clone()).collect::<Vec<_>>()
        };
        let groups = Bucket::ALL
            .into_iter()
            .map(|bucket| Group {
                bucket,
                label: bucket.label(),
                items: within(bucket, project),
            })
            .filter(|group| !group.items.is_empty())
            .collect();
        let summary = summary(conversations.len(), within(Bucket::Needs, None).len());
        Self {
            projects: projects(conversations),
            groups,
            summary,
            running: within(Bucket::Running, None).into_iter().next(),
        }
    }
}

impl Entry {
    /// The line of a conversation.
    pub(super) fn of(c: &Conversation) -> Self {
        let standing = Standing::of(c);
        let question = c
            .report
            .as_ref()
            .map(|report| report.question.as_str())
            .unwrap_or_default();
        let files = if c.pending.is_empty() {
            String::new()
        } else {
            plural(c.pending.len(), "file") + " to decide"
        };
        let tasks = c.frame.as_ref().filter(|frame| !frame.tasks.is_empty());
        let done = tasks.map(|frame| {
            (
                frame.count(crate::plan::TaskStatus::Done),
                frame.tasks.len(),
            )
        });
        let project = Project::of(c.source.as_deref()).label;
        let progress = done
            .map(|(done, all)| format!("{done} of {all} tasks"))
            .unwrap_or_default();
        let meta = [project.as_str(), &progress, &files]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        Self {
            id: c.id.clone(),
            title: c.title.clone(),
            hint: match standing.bucket {
                Bucket::Needs if !question.is_empty() => question.into(),
                Bucket::Needs => files.clone(),
                _ => String::new(),
            },
            count: done
                .map(|(done, all)| format!("{done}/{all}"))
                .unwrap_or_default(),
            meta: meta.join(" · "),
            // Whole seconds: a page only shows ages. The value is a clock reading, never negative nor huge.
            updated: std::time::Duration::try_from_secs_f64(c.updated)
                .unwrap_or_default()
                .as_secs(),
            project,
            standing,
        }
    }
}

/// Rank of a phase in its group.
pub(super) fn urgency(phase: Phase) -> u8 {
    match phase {
        Phase::Blocked | Phase::Working => 0,
        Phase::OffTrack | Phase::Queued => 1,
        Phase::Questions | Phase::Framing => 2,
        Phase::Ready => 3,
        Phase::Done => 4,
        Phase::Chat => 5,
    }
}

/// Project key of a conversation.
pub fn key_of(c: &Conversation) -> &str {
    c.source.as_deref().unwrap_or(NO_FOLDER)
}

/// The projects, which keep their place whatever moves.
fn projects(conversations: &[Conversation]) -> Vec<Project> {
    let mut found: BTreeMap<&str, Project> = BTreeMap::new();
    for c in conversations {
        let project = found
            .entry(key_of(c))
            .or_insert_with(|| Project::of(c.source.as_deref()));
        project.needs += usize::from(Standing::of(c).bucket == Bucket::Needs);
    }
    let mut found: Vec<Project> = found.into_values().collect();
    found.sort_by_key(|project| (project.key == NO_FOLDER, project.label.to_lowercase()));
    found
}

/// What waits, in words.
pub(super) fn summary(all: usize, needs: usize) -> String {
    match (all, needs) {
        (0, _) => String::new(),
        (_, 0) => "Nothing waits for you".into(),
        (_, 1) => "1 item needs you".into(),
        _ => format!("{needs} items need you"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::{Change, ChangeKind};
    use crate::plan::{Frame, Task, TaskStatus};
    use crate::report::Report;

    fn item(id: &str, source: Option<&str>, phase: Phase, updated: f64) -> Conversation {
        Conversation {
            id: id.into(),
            title: id.into(),
            source: source.map(Into::into),
            phase,
            updated,
            ..Conversation::default()
        }
    }

    fn ids(queue: &Queue) -> Vec<(&'static str, Vec<&str>)> {
        queue
            .groups
            .iter()
            .map(|g| (g.label, g.items.iter().map(|i| i.id.as_str()).collect()))
            .collect()
    }

    #[test]
    fn the_most_pressing_comes_first() {
        let all = [
            item("ready", None, Phase::Ready, 9.0),
            item("old", None, Phase::Blocked, 1.0),
            item("new", None, Phase::Blocked, 2.0),
            item("line", None, Phase::Queued, 5.0),
            item("work", Some("/h/zed/"), Phase::Working, 1.0),
            item("talk", Some("/h/Abc"), Phase::Chat, 1.0),
        ];
        let queue = Queue::of(&all, None);
        assert_eq!(
            ids(&queue),
            [
                ("Needs you", vec!["new", "old", "ready"]),
                ("Running", vec!["work", "line"]),
                ("Talk", vec!["talk"])
            ]
        );
        assert_eq!(queue.summary, "3 items need you");
        assert_eq!(queue.running.unwrap().id, "work");
        let labels: Vec<_> = queue
            .projects
            .iter()
            .map(|p| (p.label.as_str(), p.needs))
            .collect();
        assert_eq!(labels, [("Abc", 0), ("zed", 0), ("No folder", 3)]);
    }

    #[test]
    fn a_project_filters_the_groups_only() {
        let all = [
            item("a", Some("/h/a"), Phase::Done, 1.0),
            item("b", None, Phase::Ready, 1.0),
        ];
        let queue = Queue::of(&all, Some("/h/a"));
        assert_eq!(ids(&queue), [("Finished", vec!["a"])]);
        assert_eq!(
            (queue.projects.len(), queue.summary.as_str()),
            (2, "1 item needs you")
        );
        assert_eq!(
            ids(&Queue::of(&all, Some(NO_FOLDER))),
            [("Needs you", vec!["b"])]
        );
        assert_eq!(Queue::of(&[], None).summary, "");
    }

    #[test]
    fn a_line_says_what_it_waits_for() {
        let mut c = item("a", Some("/h/site"), Phase::Done, 1.9);
        c.pending = vec![Change::new("x", ChangeKind::Added); 2];
        let task = |status| Task {
            status,
            ..Task::default()
        };
        c.frame = Some(Frame {
            tasks: vec![task(TaskStatus::Done), task(TaskStatus::Dropped)],
            ..Frame::default()
        });
        let line = Entry::of(&c);
        assert_eq!(
            (line.hint.as_str(), line.count.as_str(), line.updated),
            ("2 files to decide", "1/2", 1)
        );
        assert_eq!(line.meta, "site · 1 of 2 tasks · 2 files to decide");
        c.phase = Phase::Blocked;
        c.report = Some(Report {
            question: "which?".into(),
            ..Report::default()
        });
        assert_eq!(Entry::of(&c).hint, "which?");
        c.busy = true;
        assert_eq!(Entry::of(&c).hint, "");
    }
}
