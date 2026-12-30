//! Keeps the useful part of a long output: how it starts, and above all how it ends.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use crate::tools::line::{self, short};

/// Most bytes given.
const BYTES: usize = 30_000;

/// The output, cut in the middle when it is long. The whole of it stays in `file`.
pub fn cut(output: &str, file: &Path) -> String {
    let lines: Vec<&str> = output.lines().collect();
    if output.len() <= BYTES && lines.iter().all(|line| line.len() <= line::LONGEST) {
        return output.into();
    }
    let start = fitting(lines.iter(), BYTES / 5 * 2);
    let end = fitting(lines[start..].iter().rev(), BYTES / 5 * 3);
    let hidden = lines.len() - start - end;
    let short = |lines: &[&str]| -> String {
        let short: Vec<_> = lines.iter().map(|line| short(line)).collect();
        short.join("\n")
    };
    let place = format!(
        "The whole output is in {}: search it with grep.",
        file.display()
    );
    if hidden == 0 {
        return format!("{}\n[Long lines are cut. {place}]", short(&lines));
    }
    format!(
        "{}\n[… {hidden} lines hidden. {place}]\n{}",
        short(&lines[..start]),
        short(&lines[lines.len() - end..]),
    )
}

/// The last lines of a file that is being written, `most` bytes of them.
pub fn last(file: &Path, most: u64) -> io::Result<String> {
    let mut file = File::open(file)?;
    let start = file.metadata()?.len().saturating_sub(most);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    // The first line has lost its beginning.
    let whole = text.split_once('\n').filter(|_| start > 0);
    Ok(whole.map_or(&*text, |(_, rest)| rest).to_owned())
}

/// How many of these lines hold in `room` bytes, long ones being cut.
fn fitting<'a>(lines: impl Iterator<Item = &'a &'a str>, room: usize) -> usize {
    lines
        .scan(0, |used, line| {
            *used += line.len().min(line::LONGEST) + 1;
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
        assert!(kept.len() < line::LONGEST + 200);
        assert!(kept.contains("[line cut]\n[Long lines are cut. The whole output is in /tmp/o"));
    }
}
