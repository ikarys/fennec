//! The tree: every session under its project, in the groups the user made.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::conversation::Conversation;
use crate::library::Library;
use crate::view::queue::{Entry, NO_FOLDER, Project, key_of, summary, urgency};
use crate::view::standing::Bucket;

/// Sessions the user can ask to see alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Only {
    /// The ones that wait for them.
    You,
    /// The ones being worked on.
    Working,
}

impl Only {
    /// Where these sessions stand.
    fn bucket(self) -> Bucket {
        match self {
            Self::You => Bucket::Needs,
            Self::Working => Bucket::Running,
        }
    }
}

/// What the user looks for. Nothing in it keeps everything.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Search {
    /// Words of the title, the project or the group, in any order.
    pub find: String,
    /// Sessions that stand somewhere.
    pub only: Option<Only>,
}

/// Every project, with what it holds.
#[derive(Debug, Serialize)]
pub struct Tree {
    /// In the order of the user, the pinned ones first.
    pub projects: Vec<Branch>,
    /// Only what the user looks for is there: nothing should stay folded.
    pub narrowed: bool,
    /// What to say when there is nothing to show, "" otherwise.
    pub empty: &'static str,
    /// Sessions that wait for the user. Whatever the search.
    pub you: usize,
    /// Sessions being worked on. Whatever the search.
    pub working: usize,
    /// How many wait, in words. Whatever the search.
    pub summary: String,
    /// The session that waits for the user the most. Whatever the search.
    pub next: Option<String>,
    /// The one being worked on. Whatever the search.
    pub running: Option<Entry>,
}

/// A project and what is under it.
#[derive(Debug, Serialize)]
pub struct Branch {
    /// Which one.
    #[serde(flatten)]
    pub project: Project,
    /// It is kept at the top.
    pub pinned: bool,
    /// What it holds, groups included.
    pub holds: Holds,
    /// Its groups, in the order they were made.
    pub groups: Vec<Group>,
    /// Its sessions that are in no group, the last to speak first.
    pub sessions: Vec<Entry>,
}

/// A group of a project.
#[derive(Debug, Serialize)]
pub struct Group {
    /// Its name.
    pub name: String,
    /// What it holds.
    pub holds: Holds,
    /// Its sessions, the last to speak first.
    pub sessions: Vec<Entry>,
}

/// What is inside a branch, to say it when it is folded.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Holds {
    /// Every session.
    pub all: usize,
    /// The ones that wait for the user.
    pub you: usize,
    /// The ones being worked on.
    pub working: usize,
}

impl Holds {
    /// Counts sessions.
    fn of<'a>(sessions: impl IntoIterator<Item = &'a Entry>) -> Self {
        let mut holds = Self::default();
        for entry in sessions {
            holds.all += 1;
            holds.you += usize::from(entry.standing.bucket == Bucket::Needs);
            holds.working += usize::from(entry.standing.bucket == Bucket::Running);
        }
        holds
    }
}

impl Tree {
    /// Builds the tree, narrowed to what the user looks for.
    pub fn of(conversations: &[Conversation], library: &Library, search: &Search) -> Self {
        let words: Vec<String> = search
            .find
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        let narrowed = !words.is_empty() || search.only.is_some();
        let mut all: Vec<(&Conversation, Entry)> =
            conversations.iter().map(|c| (c, Entry::of(c))).collect();
        // By what was said last: a session at work changes all the time, and must not jump about for it.
        all.sort_by(|(a, _), (b, _)| spoke(b).total_cmp(&spoke(a)).then(a.id.cmp(&b.id)));
        let wanted = |c: &Conversation, entry: &Entry| {
            let place = format!("{} {} {}", c.title, entry.project, library.group_of(&c.id));
            let place = place.to_lowercase();
            search
                .only
                .is_none_or(|only| only.bucket() == entry.standing.bucket)
                && words.iter().all(|word| place.contains(word))
        };
        let projects: Vec<Branch> = projects(conversations, library)
            .into_iter()
            .map(|project| {
                let inside = all
                    .iter()
                    .filter(|(c, entry)| key_of(c) == project.key && wanted(c, entry))
                    .map(|(_, entry)| entry.clone())
                    .collect();
                Branch::of(project, inside, library, narrowed)
            })
            .filter(|branch| !narrowed || branch.holds.all > 0)
            .collect();
        let holds = Holds::of(all.iter().map(|(_, entry)| entry));
        let first = |bucket: Bucket| {
            all.iter()
                .filter(|(_, entry)| entry.standing.bucket == bucket)
                .min_by_key(|(c, entry)| (urgency(c.phase), Reverse(entry.updated)))
                .map(|(_, entry)| entry)
        };
        Self {
            empty: match (projects.is_empty(), words.is_empty()) {
                (false, _) => "",
                (true, false) => "No session with these words.",
                (true, true) => "Nothing here now.",
            },
            narrowed,
            you: holds.you,
            working: holds.working,
            summary: summary(holds.all, holds.you),
            next: first(Bucket::Needs).map(|entry| entry.id.clone()),
            running: first(Bucket::Running).cloned(),
            projects,
        }
    }
}

impl Branch {
    /// Sorts the sessions of a project in its groups. An empty group only shows when nothing is looked for.
    fn of(project: Project, inside: Vec<Entry>, library: &Library, narrowed: bool) -> Self {
        let holds = Holds::of(&inside);
        let mut sessions = inside;
        let mut groups = Vec::new();
        for name in library.groups(&project.key) {
            let (own, rest) = sessions
                .into_iter()
                .partition::<Vec<_>, _>(|entry| library.group_of(&entry.id) == name);
            sessions = rest;
            if !narrowed || !own.is_empty() {
                groups.push(Group {
                    name: name.clone(),
                    holds: Holds::of(&own),
                    sessions: own,
                });
            }
        }
        Self {
            pinned: library.pinned(&project.key),
            project,
            holds,
            groups,
            sessions,
        }
    }
}

/// Every project, in the order of the user; the ones nobody placed come after, by name.
pub fn projects(conversations: &[Conversation], library: &Library) -> Vec<Project> {
    let found: BTreeMap<&str, Project> = conversations
        .iter()
        .map(|c| (key_of(c), Project::of(c.source.as_deref())))
        .collect();
    let mut found: Vec<Project> = found.into_values().collect();
    found.sort_by_cached_key(|project| {
        (
            library.rank(&project.key),
            project.key == NO_FOLDER,
            project.label.to_lowercase(),
        )
    });
    found
}

/// When something was last said in a session.
fn spoke(c: &Conversation) -> f64 {
    c.messages.last().map_or(c.created, |message| message.at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{Phase, Role};

    fn session(id: &str, source: Option<&str>, phase: Phase, at: f64) -> Conversation {
        let mut c = Conversation::new(id.into(), source.map(Into::into), 0.0);
        c.title = format!("Title {id}");
        c.phase = phase;
        c.updated = at;
        c.say(Role::User, "hi", at);
        c
    }

    fn all() -> Vec<Conversation> {
        vec![
            session("old", Some("/h/site"), Phase::Chat, 1.0),
            session("new", Some("/h/site"), Phase::Chat, 2.0),
            session("plan", Some("/h/site"), Phase::Ready, 3.0),
            session("stuck", Some("/h/Api"), Phase::Blocked, 1.0),
            session("work", None, Phase::Working, 1.0),
        ]
    }

    fn library() -> Library {
        let mut library = Library::default();
        library.add_group("/h/site", "UI").unwrap();
        library.add_group("/h/site", "Empty").unwrap();
        library.file("plan", "/h/site", "UI").unwrap();
        library
    }

    fn ids(sessions: &[Entry]) -> Vec<&str> {
        sessions.iter().map(|entry| entry.id.as_str()).collect()
    }

    #[test]
    fn sessions_are_under_their_project_in_their_group() {
        let tree = Tree::of(&all(), &library(), &Search::default());
        let labels: Vec<_> = tree
            .projects
            .iter()
            .map(|b| b.project.label.as_str())
            .collect();
        assert_eq!(labels, ["Api", "site", "No folder"]);
        let site = &tree.projects[1];
        assert_eq!(ids(&site.sessions), ["new", "old"]);
        let groups: Vec<_> = site
            .groups
            .iter()
            .map(|g| (g.name.as_str(), ids(&g.sessions)))
            .collect();
        assert_eq!(groups, [("UI", vec!["plan"]), ("Empty", vec![])]);
        let holds = Holds {
            all: 3,
            you: 1,
            working: 0,
        };
        assert_eq!(site.holds, holds);
        assert_eq!((tree.you, tree.working, tree.narrowed), (2, 1, false));
        assert_eq!(tree.summary, "2 items need you");
        assert_eq!(tree.next.as_deref(), Some("stuck"));
        assert_eq!(tree.running.unwrap().id, "work");
    }

    #[test]
    fn a_search_leaves_out_what_holds_nothing_and_counts_everything() {
        let look = |find: &str, only| {
            let search = Search {
                find: find.into(),
                only,
            };
            Tree::of(&all(), &library(), &search)
        };
        let tree = look("ui TITLE", None);
        assert_eq!((tree.projects.len(), tree.narrowed), (1, true));
        assert_eq!(
            (
                tree.projects[0].groups.len(),
                tree.projects[0].sessions.len()
            ),
            (1, 0)
        );
        assert_eq!((tree.you, tree.working), (2, 1));
        let tree = look("", Some(Only::Working));
        assert_eq!(ids(&tree.projects[0].sessions), ["work"]);
        assert_eq!(
            look("work", Some(Only::You)).empty,
            "No session with these words."
        );
    }
}
