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
        files::write(&path, content)?;
        let lines = content.lines().count();
        Ok(format!("{done} {} ({lines} lines).", path.display()).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::run;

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
