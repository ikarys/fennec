//! The card that asks for the user's approval: the files as a tree, and the commit it would make.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::changes::{Change, ChangeKind};
use crate::conversation::{Conversation, Phase, Proposal};
use crate::reading::Seen;

/// Where accepted files go.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Place {
    /// The folder, as the user writes it.
    pub folder: String,
    /// Its repository, when it is in one.
    pub git: Option<Git>,
    /// The files that wait and that it ignores: they go in the folder, never in a commit.
    #[serde(skip)]
    pub ignored: BTreeSet<String>,
    /// The ones to delete that nothing could give back: they stay, unless the user ticks them.
    #[serde(skip)]
    pub lost: BTreeSet<String>,
    /// How many of the files that wait the user changed meanwhile.
    #[serde(skip)]
    pub behind: usize,
    /// The commits of this branch that are nowhere else, by their whole names.
    #[serde(skip)]
    pub unsent: Vec<String>,
}

/// Above this many files they start closed: the list is read first.
const OPEN_FILES: usize = 5;

/// Above this many lines changed a file starts closed, with few others or not.
const OPEN_LINES: usize = 400;

/// What the files that git ignores stand under, apart from the ones to read.
const IGNORED: &str = "Ignored by git";

/// The repository accepted files can be committed in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Git {
    /// Its current branch, "" when there is none.
    pub branch: String,
    /// Why it takes no commit now, "" when it can.
    pub refusal: String,
}

/// The card.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Approval<'a> {
    /// Where the files go.
    pub place: Place,
    /// The files, folders first.
    pub tree: Vec<Node<'a>>,
    /// How many files.
    pub count: usize,
    /// It can be decided now.
    pub open: bool,
    /// It is put in front of the user: not while the agent works, nor once they decided.
    pub asks: bool,
    /// One line is enough to ask: this is a talk, not the end of a work.
    pub brief: bool,
    /// The files are only shown: a plan or a work comes first, or there is no folder to put them in.
    pub later: bool,
    /// Why the files cannot all go there before the user's own changes are brought in, "" when they can.
    pub behind: String,
    /// The files to delete that nothing could give back: they are left out until the user ticks them.
    pub lost: Vec<String>,
    /// The same, in words. "" when there is none.
    pub loss: String,
    /// The work is not proved.
    pub unproved: bool,
    /// What the files hold together, "" when nobody wrote it.
    pub analysis: &'a str,
    /// The proposed commit message, "" when nobody wrote it.
    pub message: &'a str,
    /// A proved work is committed without asking. `None` when that is not offered.
    pub auto_commit: Option<bool>,
}

/// A file, or a folder that holds some.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Node<'a> {
    /// Its name; several for folders that hold nothing but the next one.
    pub name: String,
    /// Its path in the folder.
    pub path: &'a str,
    /// What happened to a file, `None` for a folder.
    pub kind: Option<ChangeKind>,
    /// Lines written.
    pub added: usize,
    /// Lines taken away.
    pub removed: usize,
    /// Where the user stands with a file, `None` when they never opened it.
    pub seen: Option<Seen>,
    /// It goes, and nothing could give it back.
    pub lost: bool,
    /// How many files it holds, itself included.
    pub files: usize,
    /// It starts folded: there is hardly a reason to read what it holds.
    pub folded: bool,
    /// What a folder holds.
    pub children: Vec<Node<'a>>,
}

impl<'a> Approval<'a> {
    /// The card of a conversation, when files wait.
    pub fn of(c: &'a Conversation, place: Place) -> Option<Self> {
        let decides = c.decides_files();
        (!c.pending.is_empty()).then(|| Self {
            behind: if decides {
                behind(place.behind)
            } else {
                String::new()
            },
            tree: tree(&c.pending, &place, &|change| c.seen(change)),
            loss: loss(&place.lost),
            lost: place.lost.iter().cloned().collect(),
            place,
            count: c.pending.len(),
            open: !c.busy && decides,
            asks: decides && (!c.busy || c.activity == Proposal::WRITING),
            brief: c.phase == Phase::Chat,
            later: !decides,
            unproved: matches!(c.phase, Phase::Blocked | Phase::OffTrack),
            analysis: c
                .proposal
                .as_ref()
                .map_or("", |proposal| &proposal.analysis),
            message: c.proposal.as_ref().map_or("", |proposal| &proposal.message),
            auto_commit: c.commits_alone().then_some(c.auto_commit),
        })
    }
}

/// What the card says of files that changed in the folder too: by the user, or by another session.
fn behind(count: usize) -> String {
    match count {
        0 => String::new(),
        1 => "One of these files changed in your folder meanwhile.".into(),
        _ => format!("{count} of these files changed in your folder meanwhile."),
    }
}

/// What the card says of the files that would be lost.
fn loss(lost: &BTreeSet<String>) -> String {
    match (lost.len(), lost.first()) {
        (1, Some(path)) => format!(
            "{path} would be deleted, and nothing could give it back. It stays, unless you tick it."
        ),
        (0, _) => String::new(),
        (count, _) => format!(
            "{count} files would be deleted, and nothing could give them back. They stay, unless you tick them."
        ),
    }
}

/// Tells where the user stands with a file.
pub(super) type Reads<'r> = &'r dyn Fn(&Change) -> Option<Seen>;

/// The changes as a tree, what git ignores apart at its end, but for what would be lost: it is never folded away.
pub(super) fn tree<'a>(changes: &'a [Change], place: &Place, seen: Reads<'_>) -> Vec<Node<'a>> {
    let all = changes.iter().map(|change| (change.path.as_str(), change));
    let (apart, read): (Vec<_>, Vec<_>) =
        all.partition(|(path, _)| place.ignored.contains(*path) && !place.lost.contains(*path));
    let mut nodes = level(&read, seen);
    let few = changes.len() <= OPEN_FILES;
    nodes.iter_mut().for_each(|node| mark(node, place, few));
    if !apart.is_empty() {
        nodes.push(Node {
            folded: true,
            ..holding(IGNORED, "", level(&apart, seen))
        });
    }
    nodes
}

/// Marks the files that would be lost, and opens those that are quickly read when there are `few`.
fn mark(node: &mut Node<'_>, place: &Place, few: bool) {
    if node.kind.is_some() {
        node.lost = place.lost.contains(node.path);
        node.folded = !few || node.added + node.removed > OPEN_LINES;
    }
    let children = node.children.iter_mut();
    children.for_each(|child| mark(child, place, few));
}

/// One level of the tree: `entries` go with what is left of their path.
fn level<'a>(entries: &[(&'a str, &'a Change)], seen: Reads<'_>) -> Vec<Node<'a>> {
    let (mut folders, mut files) = (BTreeMap::<&str, Vec<(&str, &Change)>>::new(), Vec::new());
    for (rest, change) in entries {
        match rest.split_once('/') {
            Some((folder, rest)) => folders.entry(folder).or_default().push((rest, change)),
            None => files.push(file(rest, change, seen(change))),
        }
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    folders
        .into_iter()
        .map(|(name, inside)| folder(name, &inside, seen))
        .chain(files)
        .collect()
}

/// A file of the tree.
fn file<'a>(name: &str, change: &'a Change, seen: Option<Seen>) -> Node<'a> {
    let Change {
        path,
        kind,
        added,
        removed,
        ..
    } = change;
    Node {
        name: name.into(),
        path,
        kind: Some(*kind),
        added: *added,
        removed: *removed,
        seen,
        lost: false,
        files: 1,
        folded: true,
        children: Vec::new(),
    }
}

/// A folder of the tree, merged with the folder it holds when it holds nothing else.
fn folder<'a>(name: &str, inside: &[(&'a str, &'a Change)], seen: Reads<'_>) -> Node<'a> {
    let mut children = level(inside, seen);
    if let [only] = children.as_mut_slice()
        && only.kind.is_none()
    {
        let mut only = children.remove(0);
        only.name = format!("{name}/{}", only.name);
        return only;
    }
    // Every entry inside shares this folder: its path is what comes before the rest of any of them.
    let path = inside.first().map_or("", |(rest, change)| {
        change.path[..change.path.len() - rest.len()].trim_end_matches('/')
    });
    holding(name, path, children)
}

/// What holds these nodes.
fn holding<'a>(name: &str, path: &'a str, children: Vec<Node<'a>>) -> Node<'a> {
    let sum = |part: fn(&Node<'_>) -> usize| children.iter().map(part).sum();
    let (added, removed, files) = (sum(|n| n.added), sum(|n| n.removed), sum(|n| n.files));
    Node {
        name: name.into(),
        path,
        kind: None,
        added,
        removed,
        seen: None,
        lost: false,
        files,
        folded: false,
        children,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::Proposal;

    fn change(path: &str) -> Change {
        Change {
            added: 2,
            removed: 1,
            ..Change::new(path, ChangeKind::Modified)
        }
    }

    fn drawn(nodes: &[Node<'_>], depth: usize) -> Vec<String> {
        let lines = |n: &Node<'_>| {
            let own = format!(
                "{}{} [{}] {} +{}",
                " ".repeat(depth),
                n.name,
                n.path,
                n.files,
                n.added
            );
            std::iter::once(own)
                .chain(drawn(&n.children, depth + 1))
                .collect::<Vec<_>>()
        };
        nodes.iter().flat_map(lines).collect()
    }

    #[test]
    fn files_stand_in_their_folders() {
        let changes: Vec<Change> = [
            "z.md",
            "a/b/one.rs",
            "a/b/c/two.rs",
            "a/b/c/three.rs",
            "é/x",
        ]
        .map(change)
        .into();
        assert_eq!(
            drawn(&tree(&changes, &Place::default(), &|_| None), 0),
            [
                "a/b [a/b] 3 +6",
                " c [a/b/c] 2 +4",
                "  three.rs [a/b/c/three.rs] 1 +2",
                "  two.rs [a/b/c/two.rs] 1 +2",
                " one.rs [a/b/one.rs] 1 +2",
                "é [é] 1 +2",
                " x [é/x] 1 +2",
                "z.md [z.md] 1 +2"
            ]
        );
    }

    #[test]
    fn what_git_ignores_stands_apart_folded_at_the_end() {
        let changes: Vec<Change> = ["src/a.rs", "out/b.o", "out/deep/c.o", "z.log"]
            .map(change)
            .into();
        let ignored = ["out/b.o", "out/deep/c.o", "z.log"].map(String::from);
        let mut place = Place {
            ignored: ignored.into(),
            ..Place::default()
        };
        let nodes = tree(&changes, &place, &|_| None);
        assert_eq!(
            drawn(&nodes, 0),
            [
                "src [src] 1 +2",
                " a.rs [src/a.rs] 1 +2",
                "Ignored by git [] 3 +6",
                " out [out] 2 +4",
                "  deep [out/deep] 1 +2",
                "   c.o [out/deep/c.o] 1 +2",
                "  b.o [out/b.o] 1 +2",
                " z.log [z.log] 1 +2",
            ]
        );
        assert!(nodes[1].folded && !nodes[0].folded && !nodes[1].children[0].folded);
        assert!(!nodes[0].children[0].folded && nodes[1].children[1].folded);
        place.lost = ["z.log".to_owned()].into();
        let nodes = tree(&changes, &place, &|_| None);
        let lost = nodes.iter().find(|node| node.lost).unwrap();
        assert_eq!(lost.name, "z.log", "what would be lost is in sight");
    }

    #[test]
    fn a_few_short_files_start_open() {
        let mut changes: Vec<Change> = ["a", "b"].map(change).into();
        changes[1].added = OPEN_LINES;
        let folded = |changes: &[Change]| -> Vec<bool> {
            let nodes = tree(changes, &Place::default(), &|_| None);
            nodes.iter().map(|node| node.folded).collect()
        };
        assert_eq!(folded(&changes), [false, true]);
        changes.extend(["c", "d", "e", "f"].map(change));
        assert_eq!(folded(&changes), [true; 6]);
    }

    #[test]
    fn the_card_is_there_only_when_files_wait() {
        let mut c = Conversation {
            phase: Phase::OffTrack,
            source: Some("/h/site".into()),
            ..Conversation::default()
        };
        assert!(Approval::of(&c, Place::default()).is_none());
        c.set_pending(vec![change("a")]);
        c.proposal = Some(Proposal {
            analysis: "why".into(),
            message: "fix: a".into(),
        });
        let card = Approval::of(&c, Place::default()).unwrap();
        assert!(card.open && card.unproved && !card.later);
        assert_eq!(card.tree[0].seen, None);
        assert_eq!(
            (card.count, card.analysis, card.message),
            (1, "why", "fix: a")
        );
        c.read("a", 0);
        let card = Approval::of(&c, Place::default()).unwrap();
        assert_eq!(card.tree[0].seen, Some(Seen::Read));
        assert_eq!(card.behind, "");
        let late = |behind| Place {
            behind,
            ..Place::default()
        };
        let said = |c: &Conversation, count| Approval::of(c, late(count)).unwrap().behind;
        assert!(said(&c, 1).contains("One of these") && said(&c, 2).contains("2 of these"));
        c.busy = true;
        let card = Approval::of(&c, Place::default()).unwrap();
        assert!(!card.open && !card.asks && !card.brief);
        c.activity = Proposal::WRITING.into();
        assert!(Approval::of(&c, Place::default()).unwrap().asks);
        c.phase = Phase::Working;
        assert!(Approval::of(&c, Place::default()).unwrap().later);
        (c.busy, c.phase, c.source) = (false, Phase::Chat, None);
        let shown = Approval::of(&c, Place::default()).unwrap();
        assert!(shown.brief && !shown.asks);
        assert!(shown.later && !shown.open, "no folder: only shown");
    }
}
