//! Sees a model that repeats the same text without end, as small models do.

/// Characters looked at, from the end.
const WINDOW: usize = 2000;
/// Longest text whose repetition is seen.
const LONGEST: usize = 250;
/// New text between two looks.
const STRIDE: usize = 500;

/// Listens to a text as it is written.
#[derive(Debug, Default)]
pub struct Listener {
    /// All of it.
    text: String,
    /// Length at the last look.
    looked: usize,
    /// It repeats itself.
    looping: bool,
}

impl Listener {
    /// Adds what was just written.
    pub fn hear(&mut self, text: &str) {
        self.text.push_str(text);
        if self.text.len() - self.looked >= STRIDE {
            self.looked = self.text.len();
            self.looping = self.looping || period(&self.text).is_some();
        }
    }

    /// Whether it repeats itself.
    pub fn is_looping(&self) -> bool {
        self.looping
    }

    /// The text, its repetitions removed.
    pub fn into_text(mut self) -> String {
        if let Some(period) = period(&self.text) {
            let kept = self
                .text
                .floor_char_boundary(self.text.len() - WINDOW + period);
            self.text.truncate(kept);
        }
        self.text
    }
}

/// Length of what the end of the text repeats, if it only repeats.
fn period(text: &str) -> Option<usize> {
    let end = text.as_bytes().last_chunk::<WINDOW>()?;
    (1..=LONGEST).find(|period| end[*period..] == end[..WINDOW - period])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(text: &str) -> Listener {
        let mut listener = Listener::default();
        for part in text.as_bytes().chunks(7) {
            listener.hear(std::str::from_utf8(part).unwrap());
        }
        listener
    }

    #[test]
    fn the_same_sentence_again_and_again_is_seen_and_cut() {
        let sentence = "Let me check the file again. ";
        let listener = heard(&format!("I start here. {}", sentence.repeat(200)));
        assert!(listener.is_looping());
        let text = listener.into_text();
        assert!(text.starts_with("I start here. ") && text.len() < 6000 - WINDOW + 100);
    }

    #[test]
    fn a_long_text_that_goes_on_is_left_alone() {
        let text: String = (0..900).map(|line| format!("line {line}\n")).collect();
        let listener = heard(&text);
        assert!(!listener.is_looping());
        assert_eq!(listener.into_text(), text);
    }

    #[test]
    fn accents_are_never_cut_in_two() {
        let mut listener = Listener::default();
        listener.hear(&"é à ".repeat(2000));
        assert!(listener.is_looping());
        assert!(!listener.into_text().is_empty());
    }
}
