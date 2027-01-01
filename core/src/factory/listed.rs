//! A list the user wrote or pasted, read as one task for each of its items.

/// What a list holds.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Listed {
    /// The words of each task: its item, then what is under it, then what was said above the list.
    pub texts: Vec<String>,
    /// How many items were ticked already: they are not in `texts`.
    pub ticked: usize,
}

/// What is read so far.
#[derive(Default)]
struct Reading<'a> {
    /// The items, ticked or not.
    items: Vec<Item<'a>>,
    /// What was said above the next items.
    above: Vec<&'a str>,
    /// An item has it: the next words out of the list start another one.
    taken: bool,
}

/// One item, with what belongs to it.
struct Item<'a> {
    /// It is ticked.
    ticked: bool,
    /// Its own words.
    words: &'a str,
    /// The lines under it.
    under: Vec<&'a str>,
    /// What was said above its list.
    above: Vec<&'a str>,
}

impl Listed {
    /// Reads a text. What is nested under an item goes with it, and no word is lost, except the ticked items.
    pub fn read(text: &str) -> Self {
        let top = lines(text)
            .filter(|(line, code)| !code && item(line.trim_start()).is_some())
            .map(|(line, _)| depth(line))
            .min();
        let Some(top) = top else {
            return Self::default();
        };
        let mut reading = Reading::default();
        let mut blank = false;
        for (line, code) in lines(text) {
            let bare = line.trim();
            let outer = !code && depth(line) <= top;
            match item(bare) {
                Some((ticked, words)) if outer => reading.start(ticked, words),
                // Words of their own, and not the rest of the item.
                _ if outer && !bare.is_empty() && (blank || bare.starts_with('#')) => {
                    reading.say(bare.trim_start_matches('#').trim());
                }
                _ => reading.go_on(line),
            }
            blank = bare.is_empty();
        }
        reading.end()
    }
}

impl<'a> Reading<'a> {
    /// An item starts.
    fn start(&mut self, ticked: bool, words: &'a str) {
        self.taken = true;
        self.items.push(Item {
            ticked,
            words,
            under: Vec::new(),
            above: self.above.clone(),
        });
    }

    /// Something is said out of the list.
    fn say(&mut self, line: &'a str) {
        if self.taken {
            self.above.clear();
            self.taken = false;
        }
        self.above.push(line);
    }

    /// The same thing goes on.
    fn go_on(&mut self, line: &'a str) {
        match self.items.last_mut() {
            Some(item) if self.taken => item.under.push(line),
            _ => self.above.push(line),
        }
    }

    /// Nothing follows.
    fn end(mut self) -> Listed {
        // Said under the whole list: the last one has it.
        if !self.taken
            && let Some(last) = self.items.iter_mut().rfind(|item| !item.ticked)
        {
            last.under.push("");
            last.under.append(&mut self.above);
        }
        let ticked = self.items.iter().filter(|item| item.ticked).count();
        let open = self.items.iter().filter(|item| !item.ticked);
        Listed {
            texts: open.map(Item::text).collect(),
            ticked,
        }
    }
}

impl Item<'_> {
    /// The words of its task: the first line is its title.
    fn text(&self) -> String {
        let (under, above) = (outdent(&self.under), outdent(&self.above));
        let parts = [self.words, &under, &above];
        let said: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
        said.join("\n\n")
    }
}

/// The lines of a text, each with whether it is in a block of code: nothing there is an item.
fn lines(text: &str) -> impl Iterator<Item = (&str, bool)> {
    let mut code = false;
    text.lines().map(move |line| {
        let fence = line.trim_start().starts_with("```");
        let inside = code || fence;
        code ^= fence;
        (line, inside)
    })
}

/// How many blanks a line starts with.
fn depth(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).count()
}

/// The same lines, moved back to the left together, without the empty ones around them.
fn outdent(lines: &[&str]) -> String {
    let full = lines.iter().filter(|line| !line.trim().is_empty());
    let common = full.map(|line| depth(line)).min().unwrap_or(0);
    let moved = lines
        .iter()
        .map(|line| line.chars().skip(common).collect::<String>());
    let moved = moved.collect::<Vec<_>>().join("\n");
    moved.trim_start_matches('\n').trim_end().to_owned()
}

/// Whether a line is an item with words: ticked or not, and its words.
fn item(line: &str) -> Option<(bool, &str)> {
    let marked = bullet(line);
    let boxed = tick_box(marked.unwrap_or(line));
    let (ticked, words) = boxed.or(marked.map(|words| (false, words)))?;
    let words = words.trim();
    (!words.is_empty()).then_some((ticked, words))
}

/// What follows `- `, `* `, `1. ` and the like.
fn bullet(line: &str) -> Option<&str> {
    let digits = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let after = if digits.len() < line.len() {
        digits.strip_prefix(['.', ')'])
    } else {
        line.strip_prefix(['-', '*', '+', '•'])
    };
    after?.strip_prefix([' ', '\t'])
}

/// What follows a box, and whether it is ticked.
fn tick_box(line: &str) -> Option<(bool, &str)> {
    let boxes = [
        ("[ ] ", false),
        ("[x] ", true),
        ("[X] ", true),
        ("☐", false),
        ("☑", true),
        ("☒", true),
    ];
    let mut found = boxes.into_iter();
    found.find_map(|(mark, ticked)| Some((ticked, line.strip_prefix(mark)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tasks of a text.
    fn texts(text: &str) -> Vec<String> {
        Listed::read(text).texts
    }

    #[test]
    fn each_item_is_a_task_whatever_its_mark() {
        for list in [
            "- one\n- two",
            "* one\n+ two",
            "1. one\n2) two",
            "• one\n\n• two\n",
            "- [ ] one\n- [ ] two",
            "[ ] one\n☐ two",
            "  - one\r\n  - two",
        ] {
            assert_eq!(texts(list), ["one", "two"], "{list:?}");
        }
    }

    #[test]
    fn a_text_without_items_holds_no_task() {
        for text in [
            "",
            "one\ntwo",
            "---\n**bold**\n-5 degrees",
            "- \n-",
            "3.14 is pi",
        ] {
            assert_eq!(Listed::read(text), Listed::default(), "{text:?}");
        }
    }

    #[test]
    fn ticked_items_are_counted_and_left_out_with_what_is_under() {
        let listed = Listed::read("- [x] old\n  - its detail\n- [ ] new\n- [X] older");
        assert_eq!((listed.texts, listed.ticked), (vec!["new".into()], 2));
    }

    #[test]
    fn what_is_under_an_item_goes_with_it() {
        assert_eq!(
            texts("- one\n  - a\n    - b\nand more\n- two"),
            ["one\n\n  - a\n    - b\nand more", "two"]
        );
        assert_eq!(texts("- one\n\n  why\n- two"), ["one\n\nwhy", "two"]);
    }

    #[test]
    fn what_is_above_a_list_goes_with_each_of_its_items() {
        assert_eq!(
            texts("# Web\n- one\n- two\n## Server\n- three\n\nLater:\n- four"),
            [
                "one\n\nWeb",
                "two\n\nWeb",
                "three\n\nServer",
                "four\n\nLater:"
            ]
        );
        assert_eq!(texts("For the shop\n- one"), ["one\n\nFor the shop"]);
    }

    #[test]
    fn what_is_said_after_the_list_is_kept() {
        assert_eq!(texts("- one\n- two\n\nThanks"), ["one", "two\n\nThanks"]);
        assert_eq!(texts("- one\n- [x] two\n\nThanks"), ["one\n\nThanks"]);
    }

    #[test]
    fn code_holds_no_item() {
        assert_eq!(
            texts("- one\n```\n- not this\n# nor this\n```\n- two"),
            ["one\n\n```\n- not this\n# nor this\n```", "two"]
        );
    }
}
