//! What a list would add, shown before it is added.

use serde::Serialize;

use crate::factory::backlog::title;
use crate::factory::listed::Listed;
use crate::text::plural;

/// The tasks a text can be split in.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Listing {
    /// What splitting it does, on the button. "" when it is not a list.
    pub act: String,
    /// The title of each task.
    pub titles: Vec<String>,
    /// What is left out, "" for nothing.
    pub left: String,
}

impl Listing {
    /// Reads a text. A single item is one task, as the text is.
    pub fn of(text: &str) -> Self {
        let Listed { texts, ticked } = Listed::read(text);
        if texts.is_empty() || texts.len() + ticked < 2 {
            return Self::default();
        }
        Self {
            act: format!("Add {}", plural(texts.len(), "task")),
            titles: texts.iter().map(|text| title(text)).collect(),
            left: if ticked == 0 {
                String::new()
            } else {
                format!("{} already ticked, left out", plural(ticked, "item"))
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_says_what_it_would_add() {
        let listing = Listing::of("- one\n  why\n- [x] old\n- two");
        assert_eq!(listing.act, "Add 2 tasks");
        assert_eq!(listing.titles, ["one", "two"]);
        assert_eq!(listing.left, "1 item already ticked, left out");
        assert_eq!(Listing::of("- one\n- two").left, "");
    }

    #[test]
    fn what_is_no_list_is_not_split() {
        for text in ["one\ntwo", "- one", "- [x] old\n- [x] older"] {
            assert_eq!(Listing::of(text), Listing::default(), "{text:?}");
        }
    }
}
