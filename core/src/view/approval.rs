//! The card that asks for the user's approval: the files as a tree, and the commit it would make.

use std::collections::BTreeMap;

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
}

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
    /// How many files it holds, itself included.
    pub files: usize,
    /// What a folder holds.
    pub children: Vec<Node<'a>>,
}

impl<'a> Approval<'a> {
    /// The card of a conversation, when files wait.
    pub fn of(c: &'a Conversation, place: Place) -> Option<Self> {
        // What a team made is looked at first. One the user stopped gives what it has.
        let looked_at = c.phase == Phase::Chat || !c.unread_result();
        let decides = c.phase.reviewable() && c.undecided() && looked_at;
        (!c.pending.is_empty()).then(|| Self {
            place,
            tree: tree(&c.pending, &|change| c.seen(change)),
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

/// Tells where the user stands with a file.
type Reads<'r> = &'r dyn Fn(&Change) -> Option<Seen>;

/// The changes as a tree.
fn tree<'a>(changes: &'a [Change], seen: Reads<'_>) -> Vec<Node<'a>> {
    let all: Vec<(&str, &Change)> = changes
        .iter()
        .map(|change| (change.path.as_str(), change))
        .collect();
    level(&all, seen)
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
        files: 1,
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
    let sum = |part: fn(&Node<'_>) -> usize| children.iter().map(part).sum();
    let (added, removed, files) = (sum(|n| n.added), sum(|n| n.removed), sum(|n| n.files));
    Node {
        name: name.into(),
        path,
        kind: None,
        added,
        removed,
        seen: None,
        files,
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
            drawn(&tree(&changes, &|_| None), 0),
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
