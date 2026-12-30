//! Writes a whole file.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::tools::args::Args;
use crate::tools::{Output, Tool, files};

/// The tool.
pub struct Write {
    /// The folder of the work.
    pub work: PathBuf,
}

impl Tool for Write {
    fn name(&self) -> &'static str {
        "write"
    }

    fn about(&self) -> &'static str {
        "Writes a whole file, in place of what was there. The folders are made when needed. To change a part of a file, \
         use edit."
    }

    fn takes(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "From /work or absolute" },
                "content": { "type": "string", "description": "All of the file" },
            },
            "required": ["path", "content"],
        })
    }

    fn run(&self, args: &Args) -> Result<Output, String> {
        let path = files::locate(&self.work, args.text("path")?);
        let content = args.text("content")?;
        let done = if path.exists() { "Replaced" } else { "Created" };
        let said = format!(
            "{done} {} ({} lines).",
            path.display(),
            content.lines().count()
        );
        // What was there may be a picture: there is then nothing to compare with.
        let old = files::text(&path).unwrap_or_default();
        files::change(&self.work, &path, &old, content, said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::{args, run};
    use fennec_core::step::Gave;

    #[test]
    fn what_was_there_is_compared_with_what_is_written() {
        let work = tempfile::tempdir().unwrap();
        std::fs::write(work.path().join("a"), "one\n").unwrap();
        let tool = Write {
            work: work.path().into(),
        };
        let written = tool.run(&args(json!({ "path": "a", "content": "two\nthree\n" })));
        let written = written.unwrap();
        let changed = Gave::Changed {
            path: "a".into(),
            added: 2,
            removed: 1,
        };
        assert_eq!(written.gave, changed);
        assert!(
            written
                .shown
                .unwrap()
                .text
                .ends_with("-one\n+two\n+three\n")
        );
    }

    #[test]
    fn a_file_is_created_then_replaced() {
        let work = tempfile::tempdir().unwrap();
        let tool = Write {
            work: work.path().into(),
        };
        let write = |content: &str| run(&tool, json!({ "path": "a/b.txt", "content": content }));
        assert!(write("one\ntwo").unwrap().starts_with("Created"));
        assert!(write("").unwrap().starts_with("Replaced"));
        assert_eq!(std::fs::read(work.path().join("a/b.txt")).unwrap(), b"");
        assert!(
            run(&tool, json!({ "path": "a" }))
                .unwrap_err()
                .contains("`content`")
        );
        assert!(run(&tool, json!({ "path": "a", "content": "" })).is_err());
    }
}
