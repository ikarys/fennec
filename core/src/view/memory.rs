//! The settings of the memory: what is kept, where it comes from and what it costs.

use serde::Serialize;

use crate::memory::{Fact, ME, Memory, Offered, PROJECT, Sheet, is_subject, most};
use crate::text::plural;

/// All that is kept.
#[derive(Debug, PartialEq, Serialize)]
pub struct MemoryView {
    /// The sheets: the user, then the folders, then the subjects.
    pub sheets: Vec<SheetView>,
    /// What every session is told, in words.
    pub cost: String,
}

/// One sheet.
#[derive(Debug, PartialEq, Serialize)]
pub struct SheetView {
    /// What it is named by in a change.
    pub name: String,
    /// What it is about.
    pub label: String,
    /// When the agent reads it, and how full it is.
    pub note: String,
    /// What the subject covers. `None` for what is not a subject.
    pub about: Option<String>,
    /// What is on it, the oldest first.
    pub facts: Vec<FactView>,
}

/// One fact.
#[derive(Debug, PartialEq, Serialize)]
pub struct FactView {
    /// What it is named by in a change.
    pub id: u64,
    /// Its words.
    pub text: String,
    /// When it was kept, in Unix seconds.
    pub at: f64,
    /// The session it comes from, when it is still there.
    pub from: Option<Origin>,
}

/// A session something comes from.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Origin {
    /// Which one.
    pub id: String,
    /// Its name.
    pub title: String,
}

/// A fact that waits for the user, under the answer that proposes it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Keep<'a> {
    /// Where it would go, to be sent back.
    pub place: &'a str,
    /// The same, in words.
    pub label: &'a str,
    /// The fact.
    pub text: &'a str,
    /// It is kept already.
    pub kept: bool,
}

impl<'a> Keep<'a> {
    /// What the page shows of an offer.
    pub fn of(offered: &'a Offered) -> Self {
        Self {
            place: &offered.place,
            label: match offered.place.as_str() {
                ME => "you",
                PROJECT => "this project",
                subject => subject,
            },
            text: &offered.text,
            kept: offered.kept,
        }
    }
}

/// What a sheet is about, with a folder as the user reads it.
pub fn label(sheet: &str, shown: impl Fn(&str) -> String) -> String {
    match sheet {
        ME => "you".into(),
        folder if folder.starts_with('/') => shown(folder),
        subject => subject.into(),
    }
}

impl MemoryView {
    /// The view. `shown` writes a folder as the user reads it, and `title` gives the name of a session that is still there.
    pub fn of(
        memory: &Memory,
        shown: impl Fn(&str) -> String,
        title: impl Fn(&str) -> Option<String>,
    ) -> Self {
        let mut sheets: Vec<_> = memory.sheets().collect();
        sheets.sort_by_key(|(name, _)| (*name != ME, is_subject(name)));
        let sheets = sheets.into_iter().map(|(name, sheet)| SheetView {
            name: name.into(),
            label: label(name, &shown),
            note: note(name, sheet),
            about: is_subject(name).then(|| sheet.about.clone()),
            facts: sheet.facts.iter().map(|fact| line(fact, &title)).collect(),
        });
        Self {
            sheets: sheets.collect(),
            cost: format!(
                "About {} tokens at the start of every session, plus the sheet of its project.",
                tokens(&memory.told(None))
            ),
        }
    }
}

/// A fact, with the session it comes from.
fn line(fact: &Fact, title: impl Fn(&str) -> Option<String>) -> FactView {
    FactView {
        id: fact.id,
        text: fact.text.clone(),
        at: fact.at,
        from: title(&fact.from).map(|title| Origin {
            id: fact.from.clone(),
            title,
        }),
    }
}

/// When a sheet is read, and how full it is.
fn note(name: &str, sheet: &Sheet) -> String {
    let when = match name {
        ME => "told in every session",
        name if is_subject(name) => "read when it is the subject",
        _ => "told in the sessions of this folder",
    };
    let words: String = sheet.facts.iter().map(|fact| fact.text.as_str()).collect();
    format!(
        "{when} · {} of {} · about {}",
        sheet.facts.len(),
        most(name),
        plural(tokens(&words), "token")
    )
}

/// Four characters for a token, near enough to choose by.
fn tokens(text: &str) -> usize {
    text.chars().count().div_ceil(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_comes_first_then_the_folders_then_the_subjects() {
        let mut memory = Memory::default();
        let mut keep = |place: &str, from: &str| {
            let fact = Fact::new("12345678", 1.0, from);
            memory.keep(place, Some("/h/shop"), "what", fact).unwrap();
        };
        keep("images", "gone");
        keep("me", "");
        keep("project", "c_1");
        let view = MemoryView::of(
            &memory,
            |folder| folder.replace("/h", "~"),
            |id| (id == "c_1").then(|| "Talk".into()),
        );
        let labels: Vec<&str> = view.sheets.iter().map(|sheet| &*sheet.label).collect();
        assert_eq!(labels, ["you", "~/shop", "images"]);
        let [me, shop, images] = &view.sheets[..] else {
            panic!("three sheets");
        };
        assert_eq!(me.note, "told in every session · 1 of 10 · about 2 tokens");
        assert_eq!(shop.facts[0].from.as_ref().unwrap().title, "Talk");
        assert_eq!(images.facts[0].from, None);
        assert_eq!((&me.about, &images.about), (&None, &Some("what".into())));
    }
}
