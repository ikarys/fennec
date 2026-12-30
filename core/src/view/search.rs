//! What the user looks for among the sessions: words, days, and where a session stands.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::conversation::{Conversation, Message, Role};
use crate::text::plain;
use crate::view::entry::Entry;
use crate::view::standing::Bucket;

/// Characters shown before the word that was found: it must be in sight on a narrow line.
const BEFORE: usize = 14;
/// Characters shown after it.
const AFTER: usize = 120;

/// Sessions the user can ask to see alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Only {
    /// The ones that wait for them.
    You,
    /// The ones being worked on.
    Working,
    /// The ones they put away.
    Archived,
}

impl Only {
    /// Whether a session is one of them. One that was put away is only among its own.
    fn keeps(self, entry: &Entry) -> bool {
        let away = entry.care.archived;
        match self {
            Self::You => !away && entry.standing.bucket == Bucket::Needs,
            Self::Working => !away && entry.standing.bucket == Bucket::Running,
            Self::Archived => away,
        }
    }
}

/// What the user looks for. Nothing in it keeps everything.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Search {
    /// Words of the title, the project, the group or a message, in any order.
    pub find: String,
    /// Days something was said on, from their first second to the one after their last, in Unix seconds. One of them
    /// is enough. Who knows the clock of the user reads them in `find`.
    #[serde(skip)]
    pub days: Vec<Range<f64>>,
    /// Sessions that stand somewhere.
    pub only: Option<Only>,
}

/// Where the words were found in a session.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    /// The time of the message: it names it.
    pub at: f64,
    /// What comes before the word.
    pub before: String,
    /// The word, as it was written.
    pub word: String,
    /// What comes after it.
    pub after: String,
}

impl Search {
    /// Whether it leaves anything out.
    pub fn narrows(&self) -> bool {
        !self.find.trim().is_empty() || !self.days.is_empty() || self.only.is_some()
    }

    /// What to say when nothing was found.
    pub fn nothing(&self) -> &'static str {
        match (self.find.trim().is_empty(), self.days.is_empty()) {
            (true, true) if self.only == Some(Only::Archived) => "Nothing is archived.",
            (false, true) => {
                "No session with these words. A day works too: today, yesterday, 28/12."
            }
            (false, false) => "No session with these words on that day.",
            (true, false) => "Nothing was said on that day.",
            (true, true) => "Nothing here now.",
        }
    }

    /// Whether a session of this group is looked for. Notes in its line where the words were found.
    ///
    /// A word is in its name or its place, else in a message, which must hold all the ones that are not. A session that
    /// was put away has to be looked for.
    pub fn finds(&self, c: &Conversation, group: &str, entry: &mut Entry) -> bool {
        let there = match self.only {
            Some(only) => only.keeps(entry),
            None => self.narrows() || !entry.care.archived,
        };
        if !there {
            return false;
        }
        let place = plain(&format!("{} {} {group}", c.title, entry.project));
        let find = plain(&self.find);
        let words = find.split_whitespace().filter(|word| !place.contains(word));
        let words: Vec<&str> = words.collect();
        if words.is_empty() {
            return self.days.is_empty()
                || self.on_day(c.created)
                || c.messages.iter().any(|said| self.on_day(said.at));
        }
        let mut said = c.messages.iter().rev();
        entry.found = said.find_map(|said| {
            let wanted = said.role != Role::System && self.on_day(said.at);
            wanted.then(|| Found::of(said, &words))?
        });
        entry.found.is_some()
    }

    /// Whether an instant is in one of the days, when there are some.
    fn on_day(&self, at: f64) -> bool {
        self.days.is_empty() || self.days.iter().any(|day| day.contains(&at))
    }
}

impl Found {
    /// The first of these plain words in a message that holds them all.
    fn of(message: &Message, words: &[&str]) -> Option<Self> {
        let first = words.first()?;
        let seen = plain(&message.text);
        if !words.iter().all(|word| seen.contains(word)) {
            return None;
        }
        // Plain text has as many characters as the text itself.
        let start = seen[..seen.find(first)?].chars().count();
        let end = start + first.chars().count();
        let text: Vec<char> = message.text.chars().collect();
        let near = start.saturating_sub(BEFORE);
        let from = (near..start)
            .find(|&at| at == 0 || text[at - 1].is_whitespace())
            .unwrap_or(start);
        let line = |part: &[char]| -> String {
            let flat = part
                .iter()
                .map(|c| if c.is_whitespace() { ' ' } else { *c });
            flat.collect()
        };
        let cut = if from > 0 { "…" } else { "" };
        Some(Self {
            at: message.at,
            before: format!("{cut}{}", line(&text[from..start])),
            word: line(&text[start..end]),
            after: line(&text[end..text.len().min(end + AFTER)]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn talk() -> Conversation {
        let mut c = Conversation::new("c".into(), Some("/h/site".into()), 10.0);
        c.title = "Tri par durée".into();
        c.say(Role::User, "Ajoute une recette\nde Crêpes au sucre", 20.0);
        c.say(Role::Agent, "Les crêpes sont là", 120.0);
        c.say(Role::System, "Accepted 1 file", 130.0);
        c
    }

    /// What is found for these words on these days, as the page shows it. `None` when the session is left out.
    fn look(find: &str, days: Vec<Range<f64>>) -> Option<String> {
        let (c, search) = (
            talk(),
            Search {
                find: find.into(),
                days,
                only: None,
            },
        );
        let mut entry = Entry::of(&c, false);
        let kept = search.finds(&c, "UI", &mut entry);
        let shown = entry.found.map(|found| {
            format!(
                "{} {}[{}]{}",
                found.at, found.before, found.word, found.after
            )
        });
        kept.then(|| shown.unwrap_or_default())
    }

    #[test]
    fn words_are_found_in_the_name_the_place_or_one_message() {
        for (find, found) in [
            ("", Some("")),
            ("DUREE site ui", Some("")),
            ("crepes", Some("120 Les [crêpes] sont là")),
            ("sucre crepes", Some("20 …de Crêpes au [sucre]")),
            (
                "tri recette",
                Some("20 Ajoute une [recette] de Crêpes au sucre"),
            ),
            // Never said together.
            ("sucre sont", None),
            // Said by Fennec, not by them.
            ("accepted", None),
        ] {
            assert_eq!(look(find, Vec::new()).as_deref(), found, "{find}");
        }
    }

    #[test]
    fn a_day_keeps_what_was_said_then() {
        let (first, next, last) = (0.0..100.0, 100.0..200.0, 200.0..300.0);
        assert_eq!(look("", vec![first.clone()]).as_deref(), Some(""));
        assert_eq!(look("", vec![last.clone()]), None);
        assert_eq!(
            look("", vec![last.clone(), next.clone()]).as_deref(),
            Some("")
        );
        assert!(look("crepes", vec![first]).unwrap().starts_with("20 "));
        assert_eq!(look("sucre", vec![next]), None);
        assert_eq!(look("tri", vec![last]), None);
    }

    #[test]
    fn a_long_message_is_cut_around_the_word() {
        let mut said = Message::new(
            Role::User,
            format!("{} mot {}", "a".repeat(50), "b ".repeat(200)),
            1.0,
        );
        let found = Found::of(&said, &["mot"]).unwrap();
        assert_eq!((found.before.as_str(), found.after.len()), ("…", AFTER));
        said.text = "ça".into();
        assert_eq!(Found::of(&said, &["a"]).unwrap().word, "a");
    }
}
