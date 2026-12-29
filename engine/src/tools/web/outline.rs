//! The titles of a page, with their lines: enough to read only the useful part.

/// Titles given at most.
const TITLES: usize = 60;
/// Longest title given.
const TITLE: usize = 120;

/// The titles of a Markdown text, one a line, with the number of their line.
pub fn outline(markdown: &str) -> String {
    let mut in_code = false;
    let titles = markdown.lines().enumerate().filter(|(_, line)| {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        }
        !in_code && is_title(line)
    });
    let titles = titles.take(TITLES).map(|(at, line)| {
        let line = &line[..line.floor_char_boundary(TITLE)];
        format!("{}\t{line}", at + 1)
    });
    titles.collect::<Vec<_>>().join("\n")
}

/// Whether a line is a title.
fn is_title(line: &str) -> bool {
    let level = line.bytes().take_while(|byte| *byte == b'#').count();
    (1..=6).contains(&level) && line[level..].starts_with(' ')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_come_with_their_line_and_comments_in_code_do_not() {
        let page = "# One\ntext\n```\n# not a title\n```\n### Two\n#no";
        assert_eq!(outline(page), "1\t# One\n6\t### Two");
    }
}
