//! Finds a text in files.

use std::path::PathBuf;

use fennec_core::step::Gave;
use serde_json::{Value, json};

use crate::tools::args::Args;
use crate::tools::search::search;
use crate::tools::{Output, Tool, files};

/// Lines given at most.
const LINES: usize = 200;

/// The tool.
pub struct Grep {
    /// The folder of the work.
    pub work: PathBuf,
}

impl Tool for Grep {
    fn name(&self) -> &'static str {
        "grep"
    }

    fn about(&self) -> &'static str {
        "Finds the lines that match a regular expression, in a file or in all files of a folder: file, line number, \
         line. Files ignored by git are skipped."
    }

    fn takes(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "pattern": { "type": "string", "description": "Regular expression, as ripgrep takes it" },
                "path": { "type": "string", "description": "File or folder, /work when not given" },
                "include": { "type": "string", "description": "Only these files, like *.rs" },
            },
            "required": ["pattern"],
        })
    }

    fn run(&self, args: &Args) -> Result<Output, String> {
        let pattern = args.text("pattern")?;
        let path = args.maybe_text("path").unwrap_or(".");
        if !files::locate(&self.work, path).exists() {
            return Err(format!("{path} does not exist."));
        }
        let asked = [
            "--line-number",
            "--with-filename",
            "--no-heading",
            "--max-columns=300",
            "--max-columns-preview",
            "-e",
            pattern,
            "--",
            path,
        ];
        let (mut found, more) = search(&self.work, args.maybe_text("include"), &asked, LINES)?;
        if found.is_empty() {
            return Ok("Nothing matches.".to_owned().into());
        }
        let gave = Gave::Counted { count: found.len() };
        if more {
            found.push(format!(
                "[Only the first {LINES} lines. Search something narrower.]"
            ));
        }
        Ok(Output {
            gave,
            ..Output::from(found.join("\n"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::run;

    #[test]
    fn lines_are_found_with_their_place() {
        let work = tempfile::tempdir().unwrap();
        let put = |name: &str, text: &str| files::write(&work.path().join(name), text).unwrap();
        put("src/a.rs", "one\nfn two() {}\n");
        put("b.md", "fn two");
        put("ignored.rs", "fn two");
        put(".gitignore", "ignored.rs");
        let tool = Grep {
            work: work.path().into(),
        };
        let grep = |given| run(&tool, given);
        let all = grep(json!({ "pattern": "fn two" })).unwrap();
        assert_eq!(all, "./b.md:1:fn two\n./src/a.rs:2:fn two() {}");
        let some = grep(json!({ "pattern": "two", "include": "*.md" })).unwrap();
        assert_eq!(some, "./b.md:1:fn two");
        let some = grep(json!({ "pattern": "two", "include": "*.rs" })).unwrap();
        assert_eq!(
            some, "./src/a.rs:2:fn two() {}",
            "what git ignores stays out"
        );
        let one = grep(json!({ "pattern": "two", "path": "src/a.rs" })).unwrap();
        assert_eq!(one, "src/a.rs:2:fn two() {}");
        assert_eq!(
            grep(json!({ "pattern": "zzz" })).unwrap(),
            "Nothing matches."
        );
        assert!(
            grep(json!({ "pattern": "(" }))
                .unwrap_err()
                .contains("regex")
        );
        assert!(grep(json!({ "pattern": "a", "path": "none" })).is_err());
    }

    #[test]
    fn too_many_lines_are_cut() {
        let work = tempfile::tempdir().unwrap();
        files::write(&work.path().join("a"), "same\n".repeat(50_000)).unwrap();
        let tool = Grep {
            work: work.path().into(),
        };
        let found = run(&tool, json!({ "pattern": "same" })).unwrap();
        assert_eq!(found.lines().count(), LINES + 1);
    }
}
