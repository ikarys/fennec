//! What went in the folder of the user, as the page shows it once nothing more is asked.

use serde::Serialize;

use crate::conversation::Conversation;
use crate::filed::{Committed, Filed};
use crate::text::plural;
use crate::view::approval::{Node, Place, tree};

/// Files that went together.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct FiledView<'a> {
    /// Names it.
    pub id: &'a str,
    /// The first line of its commit, or how many files it is.
    pub title: String,
    /// Where it is: the commit and its branch, "" without one.
    pub place: String,
    /// The files, folders first.
    pub tree: Vec<Node<'a>>,
    /// The command that sends its commit away, "" when there is nothing to send.
    pub push: &'a str,
    /// It can be taken back.
    pub can_undo: bool,
    /// It was taken back.
    pub undone: bool,
}

impl<'a> FiledView<'a> {
    /// All of them, the newest first. `unsent` names the commits that are nowhere else: only these can be sent, or taken
    /// back.
    pub fn all(c: &'a Conversation, unsent: &[String]) -> Vec<Self> {
        let last = c.last_filed().map(|filed| filed.id.as_str());
        c.filed
            .iter()
            .rev()
            .enumerate()
            .map(|(at, filed)| {
                let mut shown = Self::of(filed, last == Some(&filed.id), unsent);
                // Only the newest ones are what one comes to see.
                if at > 0 {
                    shown.tree.iter_mut().for_each(close);
                }
                shown
            })
            .collect()
    }

    /// One of them.
    fn of(filed: &'a Filed, can_undo: bool, unsent: &[String]) -> Self {
        let commit = filed.commit.as_ref();
        let is_here = |commit: &Committed| unsent.iter().any(|name| name.starts_with(&commit.name));
        let subject = commit.and_then(|commit| commit.message.lines().next());
        let count = plural(filed.changes.len(), "file");
        Self {
            id: &filed.id,
            title: subject.map_or(count, String::from),
            place: commit.map_or(String::new(), |commit| {
                format!("{} on {}", commit.name, commit.branch)
            }),
            tree: tree(&filed.changes, &Place::default(), &|_| None),
            push: commit
                .filter(|commit| !filed.undone && is_here(commit))
                .map_or("", |commit| &commit.push),
            can_undo: can_undo && commit.is_none_or(is_here),
            undone: filed.undone,
        }
    }
}

/// Has every file start closed.
fn close(node: &mut Node<'_>) {
    node.folded |= node.kind.is_some();
    node.children.iter_mut().for_each(close);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::{Change, ChangeKind};

    #[test]
    fn what_went_is_listed_the_newest_first_and_the_last_can_come_back() {
        let changes = vec![Change::new("a", ChangeKind::Added)];
        let commit = Committed {
            name: "abc".into(),
            branch: "main".into(),
            message: "feat: a\n\nwhy".into(),
            push: "git push".into(),
        };
        let filed = |id: &str, commit| Filed {
            id: id.into(),
            at: 0.0,
            changes: changes.clone(),
            commit,
            undone: false,
        };
        let mut c = Conversation::default();
        c.file(filed("1", None));
        c.file(filed("2", Some(commit)));
        let here = ["abcdef".to_owned()];
        let told = |c: &Conversation, unsent: &[String]| -> Vec<_> {
            let all = FiledView::all(c, unsent);
            let line = |f: FiledView<'_>| (f.title, f.place, f.push.to_owned(), f.can_undo);
            all.into_iter().map(line).collect()
        };
        let shown = |c: &Conversation| told(c, &here);
        let plain = |can_undo| ("1 file".into(), String::new(), String::new(), can_undo);
        let last = |push: &str, can_undo| {
            (
                "feat: a".into(),
                "abc on main".into(),
                push.into(),
                can_undo,
            )
        };
        assert_eq!(shown(&c), [last("git push", true), plain(false)]);
        // Once others have it, there is nothing left to send nor to take back.
        assert_eq!(told(&c, &[]), [last("", false), plain(false)]);
        let closed: Vec<_> = FiledView::all(&c, &here)
            .iter()
            .map(|f| f.tree[0].folded)
            .collect();
        assert_eq!(closed, [false, true]);
        c.filed[1].undone = true;
        assert_eq!(shown(&c), [last("", false), plain(true)]);
    }
}
