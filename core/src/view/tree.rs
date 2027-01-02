//! The tree: every session under its project, in the groups the user made.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::conversation::{Conversation, Phase};
use crate::library::Library;
use crate::spent::Totals;
use crate::view::care::Leaving;
use crate::view::entry::{Entry, NO_FOLDER, Project, key_of, seconds, urgency};
use crate::view::search::Search;
use crate::view::spent::Bill;
use crate::view::standing::{Bucket, Tone};

/// How many folders and sessions a new request shows: the rest is in the tree.
const AT_HAND: usize = 5;

/// How many sessions of a branch always show, however old they are.
const KEPT: usize = 3;

/// For how long a session where nothing happens stays in sight, in seconds: a week.
const IN_SIGHT: u64 = 7 * 24 * 3600;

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
    /// The sessions that wait for the user, the most pressing first, for the page of a new request. Whatever the search.
    pub waiting: Vec<Entry>,
    /// The other sessions, the ones being worked on first, then the last to speak, for the page of a new request.
    /// Whatever the search.
    pub lately: Vec<Entry>,
    /// The folders where something was said last, for the page of a new request. Whatever the search.
    pub recent: Vec<Recent>,
    /// The session whose app runs, for who can tell.
    pub serving: Option<String>,
    /// Works of the factory that wait for the user, for who can tell.
    pub works: usize,
}

/// A folder to start from again.
#[derive(Debug, Serialize)]
pub struct Recent {
    /// Its project.
    #[serde(flatten)]
    pub project: Project,
    /// Where it is, as the user reads it.
    pub path: String,
    /// When something was last said there, in whole seconds.
    pub at: u64,
}

/// A project and what is under it.
#[derive(Debug, Serialize)]
pub struct Branch {
    /// Which one.
    #[serde(flatten)]
    pub project: Project,
    /// It is kept at the top.
    pub pinned: bool,
    /// The user put it away, and nothing was said since in what shows of it.
    pub archived: bool,
    /// What it takes to put it away or to remove it.
    pub leaving: Leaving,
    /// What it holds, groups included.
    pub holds: Holds,
    /// What it took since it is there, deleted sessions and works of the factory included, for who can tell.
    pub spent: Bill,
    /// Its groups, in the order they were made.
    pub groups: Vec<Group>,
    /// Its sessions that are in no group, the last to speak first.
    pub sessions: Vec<Stem>,
}

/// A group of a project.
#[derive(Debug, Serialize)]
pub struct Group {
    /// Its name.
    pub name: String,
    /// What it holds.
    pub holds: Holds,
    /// Its sessions, the last to speak first.
    pub sessions: Vec<Stem>,
}

/// A session, and the ones under it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Stem {
    /// The session itself.
    #[serde(flatten)]
    pub entry: Entry,
    /// What is under it, without it.
    pub holds: Holds,
    /// The sessions under it, the last to speak first.
    pub under: Vec<Entry>,
    /// Nothing happened there for a while, and nothing calls: it can stay out of sight.
    pub older: bool,
}

/// What is inside a branch, to say it when it is folded.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Holds {
    /// Every session.
    pub all: usize,
    /// The ones that wait for the user.
    pub you: usize,
    /// The ones that answered since the user last looked.
    pub unseen: usize,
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
            holds.unseen += usize::from(entry.standing.tone == Tone::New);
            holds.working += usize::from(entry.standing.bucket == Bucket::Running);
        }
        holds
    }
}

impl Stem {
    /// Puts sessions under the one they go with, when it is there too. The order is kept: a session goes where the
    /// first of the ones under it was, if that is higher.
    fn all(sessions: Vec<Entry>, library: &Library) -> Vec<Self> {
        let there: BTreeSet<String> = sessions.iter().map(|entry| entry.id.clone()).collect();
        let (below, heads): (Vec<_>, Vec<_>) = sessions
            .into_iter()
            .enumerate()
            .partition(|(_, entry)| there.contains(library.above(&entry.id)));
        let mut stems: Vec<(usize, Self)> = heads
            .into_iter()
            .map(|(at, entry)| {
                let own = below
                    .iter()
                    .filter(|(_, low)| library.above(&low.id) == entry.id);
                let first = own.clone().next().map_or(at, |(low, _)| at.min(*low));
                let under: Vec<Entry> = own.map(|(_, low)| low.clone()).collect();
                let holds = Holds::of(&under);
                (
                    first,
                    Self {
                        entry,
                        holds,
                        under,
                        older: false,
                    },
                )
            })
            .collect();
        stems.sort_by_key(|(first, _)| *first);
        stems.into_iter().map(|(_, stem)| stem).collect()
    }

    /// Whether nothing happened there since `limit`, and neither it nor what is under it calls or works.
    fn rests(&self, limit: u64) -> bool {
        let calls = Holds::of(std::iter::once(&self.entry).chain(&self.under));
        let last = self.under.iter().map(|entry| entry.updated);
        let last = last.fold(self.entry.updated, u64::max);
        (calls.you, calls.unseen, calls.working) == (0, 0, 0) && last < limit
    }

    /// Marks the ones that can stay out of sight. A single one stays: the line that says so would take its place.
    fn put_back(sessions: &mut [Self], limit: u64) {
        let rest = sessions.iter_mut().skip(KEPT);
        let mut old: Vec<_> = rest.filter(|stem| stem.rests(limit)).collect();
        if old.len() > 1 {
            old.iter_mut().for_each(|stem| stem.older = true);
        }
    }
}

impl Tree {
    /// Builds the tree, narrowed to what the user looks for.
    pub fn of(conversations: &[Conversation], library: &Library, search: &Search) -> Self {
        let narrowed = search.narrows();
        let mut all: Vec<(&Conversation, Entry)> = conversations
            .iter()
            .map(|c| (c, Entry::of(c, is_archived(c, library))))
            .collect();
        // By what was said last: a session at work changes all the time, and must not jump about for it.
        all.sort_by(|(a, _), (b, _)| spoke(b).total_cmp(&spoke(a)).then(a.id.cmp(&b.id)));
        let found: Vec<(&Conversation, Entry)> = all
            .iter()
            .filter_map(|(c, entry)| {
                let mut entry = entry.clone();
                let kept = search.finds(c, library.group_of(&c.id), &mut entry);
                kept.then_some((*c, entry))
            })
            .collect();
        let projects: Vec<Branch> = projects(conversations, library)
            .into_iter()
            .map(|project| {
                let inside = found
                    .iter()
                    .filter(|(c, _)| key_of(c) == project.key)
                    .map(|(_, entry)| entry.clone())
                    .collect();
                let whole: Vec<&Conversation> = conversations
                    .iter()
                    .filter(|c| key_of(c) == project.key)
                    .collect();
                let archived = whole.iter().filter(|c| is_archived(c, library)).count();
                let leaving = Leaving::of(&whole, archived);
                Branch::of(project, leaving, inside, library, narrowed)
            })
            // With all its sessions put away, a project goes with them.
            .filter(|branch| branch.holds.all > 0)
            .collect();
        // What was put away no longer calls.
        all.retain(|(_, entry)| !entry.care.archived);
        let holds = Holds::of(all.iter().map(|(_, entry)| entry));
        let mut waiting: Vec<_> = all
            .iter()
            .filter(|(_, entry)| entry.standing.bucket == Bucket::Needs)
            .collect();
        // A question holds the work up, whenever it was asked.
        let rank = |c: &Conversation| match c.questions() {
            [] => urgency(c.phase),
            _ => urgency(c.phase).min(urgency(Phase::Questions)),
        };
        waiting.sort_by_key(|(c, entry)| (rank(c), Reverse(entry.updated)));
        let mut lately: Vec<_> = all
            .iter()
            .filter(|(_, entry)| entry.standing.bucket != Bucket::Needs)
            .collect();
        lately.sort_by_key(|(_, entry)| entry.standing.bucket != Bucket::Running);
        Self {
            empty: if projects.is_empty() {
                search.nothing()
            } else {
                ""
            },
            narrowed,
            you: holds.you,
            working: holds.working,
            waiting: waiting
                .iter()
                .take(AT_HAND)
                .map(|(_, entry)| entry.clone())
                .collect(),
            lately: lately
                .iter()
                .take(AT_HAND)
                .map(|(_, entry)| entry.clone())
                .collect(),
            recent: recent(all.iter().map(|(c, _)| *c)),
            serving: None,
            works: 0,
            projects,
        }
    }

    /// Marks the sessions that can stay out of sight `now`. What is looked for always shows.
    #[must_use]
    pub fn with_older(mut self, now: f64) -> Self {
        if self.narrowed {
            return self;
        }
        let limit = seconds(now).saturating_sub(IN_SIGHT);
        for branch in &mut self.projects {
            Stem::put_back(&mut branch.sessions, limit);
            for group in &mut branch.groups {
                Stem::put_back(&mut group.sessions, limit);
            }
        }
        self
    }

    /// Says what each project took.
    #[must_use]
    pub fn with_spent(mut self, totals: &Totals) -> Self {
        for branch in &mut self.projects {
            branch.spent = Bill::of(totals.of(&branch.project.key));
        }
        self
    }
}

impl Branch {
    /// Sorts the sessions of a project in its groups. An empty group only shows when nothing is looked for.
    fn of(
        project: Project,
        leaving: Leaving,
        inside: Vec<Entry>,
        library: &Library,
        narrowed: bool,
    ) -> Self {
        let holds = Holds::of(&inside);
        let archived = library.closed_at(&project.key).is_some()
            && inside.iter().all(|entry| entry.care.archived);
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
                    sessions: Stem::all(own, library),
                });
            }
        }
        Self {
            pinned: library.pinned(&project.key),
            archived,
            leaving,
            project,
            holds,
            spent: Bill::default(),
            groups,
            sessions: Stem::all(sessions, library),
        }
    }
}

/// The folders of these sessions, which come the last to speak first.
fn recent<'a>(sessions: impl Iterator<Item = &'a Conversation>) -> Vec<Recent> {
    let mut seen = BTreeSet::new();
    sessions
        .filter_map(|c| Some((c, c.source.as_deref()?)))
        .filter(|(_, folder)| seen.insert(*folder))
        .take(AT_HAND)
        .map(|(c, folder)| Recent {
            project: Project::of(Some(folder)),
            path: folder.into(),
            at: seconds(spoke(c)),
        })
        .collect()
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

/// Whether a session is put away, alone or with its project. Something said since brings it back.
pub fn is_archived(c: &Conversation, library: &Library) -> bool {
    let away = [library.archived_at(&c.id), library.closed_at(key_of(c))];
    away.into_iter().flatten().any(|at| spoke(c) <= at)
}

/// When something was last said in a session.
pub fn spoke(c: &Conversation) -> f64 {
    c.messages.last().map_or(c.created, |message| message.at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::Role;
    use crate::plan::Question;
    use crate::view::search::Only;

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

    #[test]
    fn a_question_comes_before_a_plan_wherever_it_was_asked() {
        let mut all = all();
        all[0].asked = vec![Question::default()];
        let tree = Tree::of(&all, &Library::default(), &Search::default());
        let waiting: Vec<_> = tree.waiting.iter().map(|one| one.id.as_str()).collect();
        assert_eq!(waiting, ["stuck", "old", "plan"]);
    }

    #[test]
    fn old_sessions_are_set_apart_unless_they_call_or_are_looked_for() {
        const DAY: f64 = 86_400.0;
        let now = 100.0 * DAY;
        let ago =
            |id: &str, phase, days: f64| session(id, Some("/h/site"), phase, now - days * DAY);
        let mut all = vec![
            ago("a", Phase::Chat, 20.0),
            ago("b", Phase::Chat, 21.0),
            ago("c", Phase::Chat, 22.0),
            ago("d", Phase::Chat, 23.0),
            ago("plan", Phase::Ready, 24.0),
            ago("head", Phase::Chat, 25.0),
            ago("under", Phase::Ready, 26.0),
        ];
        let mut library = Library::default();
        library.put_under("under", "head").unwrap();
        let older = |all: &[Conversation], find: &str| {
            let search = Search {
                find: find.into(),
                ..Search::default()
            };
            let tree = Tree::of(all, &library, &search).with_older(now);
            let stems = tree.projects[0].sessions.iter();
            let old = stems.filter(|stem| stem.older);
            old.map(|stem| stem.entry.id.clone()).collect::<Vec<_>>()
        };
        assert!(older(&all, "").is_empty(), "one alone stays");
        all.push(ago("e", Phase::Chat, 30.0));
        assert_eq!(older(&all, ""), ["d", "e"], "what calls stays");
        assert!(older(&all, "title").is_empty());
        all.push(ago("new", Phase::Chat, 1.0));
        assert_eq!(older(&all, ""), ["c", "d", "e"], "three always show");
    }

    fn library() -> Library {
        let mut library = Library::default();
        library.add_group("/h/site", "UI").unwrap();
        library.add_group("/h/site", "Empty").unwrap();
        library.file("plan", "/h/site", "UI").unwrap();
        library
    }

    fn ids(sessions: &[Stem]) -> Vec<&str> {
        sessions.iter().map(|stem| stem.entry.id.as_str()).collect()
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
            unseen: 0,
        };
        assert_eq!(site.holds, holds);
        assert_eq!((tree.you, tree.working, tree.narrowed), (2, 1, false));
        let waiting: Vec<_> = tree.waiting.iter().map(|one| one.id.as_str()).collect();
        assert_eq!(waiting, ["stuck", "plan"]);
        let lately: Vec<_> = tree.lately.iter().map(|one| one.id.as_str()).collect();
        assert_eq!(lately, ["work", "new", "old"], "what works comes first");
        let recent: Vec<_> = tree
            .recent
            .iter()
            .map(|one| (one.project.label.as_str(), one.at))
            .collect();
        assert_eq!(recent, [("site", 3), ("Api", 1)], "each folder once");
        let mut later = all();
        later.push(session("later", None, Phase::Blocked, 2.0));
        let tree = Tree::of(&later, &library(), &Search::default());
        assert_eq!(tree.waiting[0].id, "later");
    }

    #[test]
    fn a_session_is_under_another_one_and_counted_in_its_project() {
        let mut library = library();
        library.put_under("new", "old").unwrap();
        library.put_under("plan", "old").unwrap();
        let tree = Tree::of(&all(), &library, &Search::default());
        let site = &tree.projects[1];
        assert_eq!((ids(&site.sessions), site.holds.all), (vec!["old"], 3));
        let old = &site.sessions[0];
        let under: Vec<_> = old.under.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!((under, old.holds.you), (vec!["plan", "new"], 1));

        let mut more = all();
        more.push(session("mid", Some("/h/site"), Phase::Chat, 1.5));
        let tree = Tree::of(&more, &library, &Search::default());
        let order = ids(&tree.projects[1].sessions);
        assert_eq!(order, ["old", "mid"], "what is under it was said last");

        let search = Search {
            find: "title plan".into(),
            ..Search::default()
        };
        let tree = Tree::of(&all(), &library, &search);
        let alone = ids(&tree.projects[0].sessions);
        assert_eq!(alone, ["plan"], "found without the one it is under");
    }

    #[test]
    fn what_is_put_away_is_only_there_when_it_is_looked_for() {
        let mut library = library();
        for (id, at) in [("stuck", 5.0), ("old", 5.0), ("work", 5.0)] {
            library.archive(id, Some(at));
        }
        let look = |library: &Library, find: &str, only| {
            let search = Search {
                find: find.into(),
                only,
                ..Search::default()
            };
            Tree::of(&all(), library, &search)
        };
        let shown = |tree: &Tree| {
            let entries = tree.projects.iter().flat_map(|one| {
                let inside = one.groups.iter().flat_map(|group| &group.sessions);
                one.sessions.iter().chain(inside)
            });
            let ids = entries.map(|stem| stem.entry.id.clone());
            ids.collect::<Vec<_>>().join(" ")
        };
        let tree = look(&library, "", None);
        assert_eq!(shown(&tree), "new plan", "a project goes with its sessions");
        assert_eq!((tree.you, tree.working), (1, 0), "it no longer calls");
        assert_eq!(tree.waiting[0].id, "plan");
        assert_eq!(
            shown(&look(&library, "title", None)),
            "stuck new old plan work"
        );
        assert_eq!(shown(&look(&library, "", Some(Only::You))), "plan");
        let away = look(&library, "", Some(Only::Archived));
        assert_eq!(shown(&away), "stuck old work");
        library.archive("old", Some(0.5));
        let tree = look(&library, "", None);
        assert_eq!(shown(&tree), "new old plan", "something was said since");
        library.archive("work", None);
        library.forget("stuck");
        let none = look(&library, "", Some(Only::Archived));
        assert_eq!(
            (shown(&none).as_str(), none.empty),
            ("", "Nothing is archived.")
        );
    }

    #[test]
    fn a_project_is_put_away_whole_and_comes_back_as_it_was() {
        let mut library = library();
        library.archive("old", Some(5.0));
        library.close("/h/site", Some(5.0));
        let look = |library: &Library, all: &[Conversation], only| {
            let search = Search {
                only,
                ..Search::default()
            };
            let tree = Tree::of(all, library, &search);
            let found = tree.projects.into_iter();
            found
                .map(|one| (one.project.label, one.archived, one.holds.all))
                .collect::<Vec<_>>()
        };
        let line = |label: &str, archived, all| (label.to_owned(), archived, all);
        let others = [line("Api", false, 1), line("No folder", false, 1)];
        let away = Some(Only::Archived);
        assert_eq!(look(&library, &all(), None), others);
        assert_eq!(look(&library, &all(), away), [line("site", true, 3)]);

        let mut more = all();
        more[1].say(Role::User, "again", 6.0);
        let back = line("site", false, 1);
        assert!(look(&library, &more, None).contains(&back));
        assert_eq!(look(&library, &more, away), [line("site", true, 2)]);

        library.close("/h/site", None);
        let whole = line("site", false, 2);
        assert!(look(&library, &all(), None).contains(&whole));
        let alone = line("site", false, 1);
        assert_eq!(look(&library, &all(), away), [alone], "put away before");
    }

    #[test]
    fn a_search_leaves_out_what_holds_nothing_and_counts_everything() {
        let look = |find: &str, only| {
            let search = Search {
                find: find.into(),
                only,
                ..Search::default()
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
        let nothing = look("work", Some(Only::You)).empty;
        assert!(nothing.starts_with("No session with these words."));
    }
}
