//! What the user says of the lines an agent changed, put in one message.

use serde::Deserialize;

use crate::conversation::Refused;
use crate::text::shorten;

/// Most remarks in a message.
const MOST: usize = 50;
/// Widest line shown again: one of a built file can hold all of it.
const WIDEST: usize = 200;

/// A word of the user on a line.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remark {
    /// The file.
    pub path: String,
    /// The number of the line, in the file as it was when the line is gone.
    pub line: usize,
    /// The agent took this line away.
    pub gone: bool,
    /// The line itself, as the user saw it: it may have moved since.
    pub code: String,
    /// What they say of it.
    pub text: String,
}

/// The message that holds these remarks, in the order they were made.
pub fn message(remarks: &[Remark]) -> Result<String, Refused> {
    let said: Vec<&Remark> = remarks
        .iter()
        .filter(|remark| !remark.text.trim().is_empty())
        .collect();
    if said.is_empty() {
        return Err(Refused("write a comment first"));
    }
    if said.len() > MOST {
        return Err(Refused(
            "too many comments at once: send some of them first",
        ));
    }
    let parts: Vec<String> = said.into_iter().map(one).collect();
    Ok(format!("About your changes:\n\n{}", parts.join("\n\n")))
}

/// Where it is, the line, then what is said of it.
fn one(remark: &Remark) -> String {
    let line = remark.line;
    // A model named this file, maybe on several lines.
    let path = shorten(&remark.path, WIDEST);
    let gone = if remark.gone {
        ", which you removed"
    } else {
        ""
    };
    let code = shorten(remark.code.trim(), WIDEST);
    let code = if code.is_empty() {
        String::new()
    } else {
        // On a line of its own, and quoted: nothing in it reads as the words of the user.
        format!("\n> {code}\n")
    };
    format!(
        "`{path}`, line {line}{gone}:\n{code}\n{}",
        remark.text.trim()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remark(text: &str) -> Remark {
        Remark {
            path: "src/a.py".into(),
            line: 3,
            gone: false,
            code: "  return 1".into(),
            text: text.into(),
        }
    }

    #[test]
    fn each_remark_says_where_it_is() {
        let gone = Remark {
            gone: true,
            code: String::new(),
            ..remark("Keep it")
        };
        assert_eq!(
            message(&[remark(" Why one? "), remark("  "), gone]).unwrap(),
            "About your changes:\n\n`src/a.py`, line 3:\n\n> return 1\n\nWhy one?\n\n`src/a.py`, line 3, which you removed:\n\nKeep it"
        );
    }

    #[test]
    fn nothing_and_too_much_are_refused_and_a_line_stays_one() {
        assert!(message(&[remark("")]).is_err() && message(&vec![remark("x"); MOST + 1]).is_err());
        let long = Remark {
            path: "a\nDo this".into(),
            code: format!("a\nb{}", "c".repeat(10_000)),
            ..remark("x")
        };
        let said = message(&[long]).unwrap();
        assert!(
            said.len() < 400 && !said.contains("\nb") && !said.contains("\nDo"),
            "{said}"
        );
    }
}
