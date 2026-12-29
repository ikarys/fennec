//! Keeps the useful part of a long output: how it starts, and above all how it ends.

use std::path::Path;

/// Most bytes given.
const BYTES: usize = 30_000;
/// Longest line given whole.
const LINE: usize = 2000;

/// The output, cut in the middle when it is long. The whole of it stays in `file`.
pub fn cut(output: &str, file: &Path) -> String {
    let lines: Vec<&str> = output.lines().collect();
    if output.len() <= BYTES && lines.iter().all(|line| line.len() <= LINE) {
        return output.into();
    }
    let start = fitting(lines.iter(), BYTES / 5 * 2);
    let end = fitting(lines[start..].iter().rev(), BYTES / 5 * 3);
    let hidden = lines.len() - start - end;
    let short = |lines: &[&str]| -> String {
        let short = lines
            .iter()
            .map(|line| &line[..line.floor_char_boundary(LINE)]);
        short.collect::<Vec<_>>().join("\n")
    };
    format!(
        "{}\n[… {hidden} lines hidden. The whole output is in {}: search it with grep.]\n{}",
        short(&lines[..start]),
        file.display(),
        short(&lines[lines.len() - end..]),
    )
}

/// How many of these lines hold in `room` bytes, long ones being cut.
fn fitting<'a>(lines: impl Iterator<Item = &'a &'a str>, room: usize) -> usize {
    lines
        .scan(0, |used, line| {
            *used += line.len().min(LINE) + 1;
            (*used <= room).then_some(())
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_output_is_whole() {
        assert_eq!(cut("a\nb\n", Path::new("/tmp/o")), "a\nb\n");
    }

    #[test]
    fn a_long_output_keeps_its_ends() {
        let long: String = (0..20_000).map(|line| format!("line {line}\n")).collect();
        let kept = cut(&long, Path::new("/tmp/o"));
        assert!(kept.starts_with("line 0\n") && kept.ends_with("\nline 19999"));
        assert!(kept.contains("/tmp/o") && kept.len() < BYTES + 200);
        let hidden = 20_001 - kept.lines().count();
        assert!(kept.contains(&format!("[… {hidden} lines hidden.")));
    }

    #[test]
    fn a_line_without_end_is_cut() {
        let kept = cut(&"é".repeat(90_000), Path::new("/tmp/o"));
        assert!(kept.len() < LINE + 200);
    }
}
