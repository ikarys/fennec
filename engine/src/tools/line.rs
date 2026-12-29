//! One line of a file or of an output, given to the model.

use std::borrow::Cow;

/// Longest line given whole, in bytes: beyond, it is data or built code.
pub const LONGEST: usize = 2000;

/// The line, or its start and a mark when it is too long.
pub fn short(line: &str) -> Cow<'_, str> {
    if line.len() <= LONGEST {
        return line.into();
    }
    let kept = &line[..line.floor_char_boundary(LONGEST)];
    format!("{kept}… [line cut]").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_whole_or_says_that_it_is_cut() {
        assert_eq!(short("é"), "é");
        let cut = short(&"é".repeat(LONGEST)).into_owned();
        assert!(cut.ends_with("é… [line cut]") && cut.len() < LONGEST + 20);
    }
}
