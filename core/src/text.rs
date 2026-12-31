//! Small text helpers shared by the domain.

use serde_json::{Deserializer, Value};

/// Collapses blanks and cuts at a word, so that the result holds in `width` characters.
///
/// A single word longer than `width` is cut inside.
pub fn shorten(text: &str, width: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let whole = words.join(" ");
    if whole.chars().count() <= width {
        return whole;
    }
    let mut kept = String::new();
    for word in words {
        let gap = usize::from(!kept.is_empty());
        if kept.chars().count() + gap + word.chars().count() + 1 > width {
            break;
        }
        if gap == 1 {
            kept.push(' ');
        }
        kept.push_str(word);
    }
    if kept.is_empty() {
        kept = whole.chars().take(width.saturating_sub(1)).collect();
    }
    kept.push('…');
    kept
}

/// The same text, starting with a capital.
pub fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next();
    first.map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// `count` with its word, plural when needed: "1 file", "3 files".
pub fn plural(count: usize, word: &str) -> String {
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}

/// `text` with `new` in the place of `old`, where it stands as a word of its own: "4" is not in "5400".
pub fn put_right(text: &str, old: &str, new: &str) -> String {
    let joins = |side: Option<char>, edge: Option<char>| {
        let part = |c: char| c.is_alphanumeric() || c == '_';
        side.is_some_and(part) && edge.is_some_and(part)
    };
    let (mut put, mut from) = (String::new(), 0);
    for (at, _) in text.match_indices(old) {
        let end = at + old.len();
        let before = joins(text[..at].chars().next_back(), old.chars().next());
        let after = joins(text[end..].chars().next(), old.chars().next_back());
        if !before && !after {
            put += &text[from..at];
            put += new;
            from = end;
        }
    }
    put + &text[from..]
}

/// "27.2 GB": a size on the disk, short.
pub fn weight(bytes: u64) -> String {
    const STEP: f64 = 1024.0;
    let mut size = bytes as f64 / STEP / STEP;
    let mut unit = "MB";
    // What would be written 1024 goes to the next unit.
    if size >= STEP - 0.5 {
        (size, unit) = (size / STEP, "GB");
    }
    match size {
        size if size < 0.1 => "< 0.1 MB".into(),
        size if size < 9.95 || unit == "GB" => format!("{size:.1} {unit}"),
        size => format!("{size:.0} {unit}"),
    }
}

/// A text without capitals nor accents, to compare it. It has as many characters.
pub fn plain(text: &str) -> String {
    // ponytail: the letters of western Europe, written as one character. A crate folds the others if they are needed.
    let letter = |c: char| match c.to_lowercase().next().unwrap_or(c) {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ÿ' => 'y',
        '’' => '\'',
        lower => lower,
    };
    text.chars().map(letter).collect()
}

/// How long something took: "0.4 s", "12 s", "3 min 5 s", "1 h 2 min".
pub fn lasted(ms: u64) -> String {
    if ms < 9950 {
        let tenths = (ms + 50) / 100;
        return format!("{}.{} s", tenths / 10, tenths % 10);
    }
    let seconds = (ms + 500) / 1000;
    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, 0, seconds) => format!("{seconds} s"),
        (0, minutes, 0) => format!("{minutes} min"),
        (0, minutes, seconds) => format!("{minutes} min {seconds} s"),
        (hours, 0, _) => format!("{hours} h"),
        (hours, minutes, _) => format!("{hours} h {minutes} min"),
    }
}

/// "1.2k", "2.3M": a number of tokens, short.
pub fn kilo(count: u64) -> String {
    match count {
        0..1000 => count.to_string(),
        1000..10_000 => format!("{:.1}k", count as f64 / 1000.0),
        10_000..999_500 => format!("{}k", (count + 500) / 1000),
        _ => format!("{:.1}M", count as f64 / 1_000_000.0),
    }
}

/// The last `max` characters of a text.
pub fn tail(text: &str, max: usize) -> &str {
    let skipped = text.chars().count().saturating_sub(max);
    text.char_indices()
        .nth(skipped)
        .map_or("", |(at, _)| &text[at..])
}

/// The first `max` characters of a text.
pub fn head(text: &str, max: usize) -> &str {
    text.char_indices()
        .nth(max)
        .map_or(text, |(at, _)| &text[..at])
}

/// A text without its middle when it is longer than `most` bytes: how it starts, and above all how it ends.
pub fn clip(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.to_owned();
    }
    let start = text.floor_char_boundary(most / 3);
    let end = text.ceil_char_boundary(text.len() - most / 3 * 2);
    // At whole lines, when there are some.
    let start = text[..start].rfind('\n').map_or(start, |at| at + 1);
    let end = text[end..].find('\n').map_or(end, |at| end + at + 1);
    let hidden = plural(text[start..end].lines().count(), "line");
    format!("{}[… {hidden} hidden …]\n{}", &text[..start], &text[end..])
}

/// What went wrong, with the words of a server in place of the JSON it wrapped them in.
pub fn complaint(raw: &str) -> String {
    let Some((before, json)) = raw.find('{').map(|at| raw.split_at(at)) else {
        return raw.to_owned();
    };
    let mut read = Deserializer::from_str(json).into_iter::<Value>();
    let Some(Ok(body)) = read.next() else {
        return raw.to_owned();
    };
    let places = ["/error/message", "/error", "/message", "/detail"];
    let words = places
        .iter()
        .find_map(|place| body.pointer(place)?.as_str())
        .filter(|words| !words.trim().is_empty());
    words.map_or_else(
        || raw.to_owned(),
        |words| format!("{before}{}{}", words.trim(), &json[read.byte_offset()..]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_has_no_capital_nor_accent_and_the_same_length() {
        assert_eq!(plain("Où ÇA, l’Été ? İ"), "ou ca, l'ete ? i");
    }

    #[test]
    fn clip_keeps_both_ends_at_whole_lines() {
        assert_eq!(clip("a\nb", 3), "a\nb");
        let long: String = (0..1000).map(|line| format!("line {line}\n")).collect();
        let kept = clip(&long, 900);
        assert!(kept.starts_with("line 0\n") && kept.ends_with("\nline 999\n") && kept.len() < 950);
        let hidden = 1001 - kept.lines().count();
        assert!(kept.contains(&format!("\n[… {hidden} lines hidden …]\nline ")));
        assert!(clip(&"é".repeat(1000), 100).contains("[… 1 line hidden …]"));
    }

    #[test]
    fn shorten_cuts_at_a_word() {
        assert_eq!(shorten("  one\n two  ", 20), "one two");
        assert_eq!(shorten("one two three", 9), "one two…");
        assert_eq!(shorten("abcdefgh", 4), "abc…");
        assert_eq!(shorten("", 4), "");
    }

    #[test]
    fn head_and_tail_count_characters_not_bytes() {
        assert_eq!(tail("héé", 2), "éé");
        assert_eq!(head("héé", 2), "hé");
        assert_eq!((tail("a", 5), head("a", 5)), ("a", "a"));
        assert_eq!((tail("", 0), head("ab", 0)), ("", ""));
    }

    #[test]
    fn a_complaint_is_read_out_of_its_json() {
        for (raw, words) in [
            (
                r#"HTTP 500: {"error": {"message": "no memory", "code": 500}}"#,
                "HTTP 500: no memory",
            ),
            (
                r#"HTTP 500: {"error": "no memory"} (twice)"#,
                "HTTP 500: no memory (twice)",
            ),
            (r#"{"detail": "not found"}"#, "not found"),
            (r#"HTTP 500: {"code": 1}"#, r#"HTTP 500: {"code": 1}"#),
            (r#"HTTP 500: {"error": "cut"#, r#"HTTP 500: {"error": "cut"#),
            ("no {braces} here", "no {braces} here"),
            ("overflow", "overflow"),
        ] {
            assert_eq!(complaint(raw), words);
        }
    }

    #[test]
    fn only_a_whole_word_is_put_right() {
        let put = |text: &str| put_right(text, "40", "50");
        assert_eq!(put("40 == 5400, x40, (40)"), "50 == 5400, x40, (50)");
        assert_eq!(put_right("a == b", "== b", "== é"), "a == é");
        assert_eq!(put_right("nothing", "40", "50"), "nothing");
    }

    #[test]
    fn plural_follows_the_count() {
        assert_eq!(
            (plural(1, "file"), plural(0, "file")),
            ("1 file".into(), "0 files".into())
        );
    }

    #[test]
    fn tokens_are_said_short() {
        let said = [999, 1000, 9_940, 10_000, 48_600].map(kilo);
        assert_eq!(said, ["999", "1.0k", "9.9k", "10k", "49k"]);
    }

    #[test]
    fn a_size_is_said_in_the_unit_that_fits() {
        const MB: u64 = 1024 * 1024;
        let said = [0, MB / 2, 9 * MB, 122 * MB, 1023 * MB + MB / 2, 27_812 * MB].map(weight);
        assert_eq!(
            said,
            [
                "< 0.1 MB", "0.5 MB", "9.0 MB", "122 MB", "1.0 GB", "27.2 GB"
            ]
        );
    }

    #[test]
    fn a_time_is_said_with_what_matters_of_it() {
        for (ms, said) in [
            (0, "0.0 s"),
            (380, "0.4 s"),
            (9_949, "9.9 s"),
            (9_950, "10 s"),
            (59_600, "1 min"),
            (185_000, "3 min 5 s"),
            (3_600_000, "1 h"),
            (3_725_000, "1 h 2 min"),
        ] {
            assert_eq!(lasted(ms), said);
        }
    }
}
