//! Finds files by their name.

use std::path::{Path, PathBuf};

use fennec_core::step::Gave;
use serde_json::{Value, json};

use crate::tools::args::Args;
use crate::tools::search::search;
use crate::tools::{Output, Tool, files};

/// Files given at most.
const FILES: usize = 300;

/// The tool.
pub struct Glob {
    /// The folder of the work.
    pub work: PathBuf,
}

impl Tool for Glob {
    fn name(&self) -> &'static str {
        "glob"
    }

    fn about(&self) -> &'static str {
        "Finds files by name, like *.rs or src/**/test_*.py, in a folder and all it holds. Files ignored by git are \
         skipped."
    }

    fn takes(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "pattern": { "type": "string" },
                "path": { "type": "string", "description": "Folder, /work when not given" },
            },
            "required": ["pattern"],
        })
    }

    fn run(&self, args: &Args) -> Result<Output, String> {
        let pattern = args.text("pattern")?;
        let path = args.maybe_text("path").unwrap_or_default();
        let folder = files::locate(&self.work, path);
        if !folder.is_dir() {
            return Err(format!("{path} is not a folder."));
        }
        let (found, more) = search(&folder, Some(pattern), &["--files"], FILES)?;
        if found.is_empty() {
            return Ok("No file has such a name.".to_owned().into());
        }
        let named = found.iter().map(|name| Path::new(path).join(name));
        let mut names: Vec<String> = named.map(|name| name.display().to_string()).collect();
        if more {
            names.push(format!(
                "[Only the first {FILES} files. Search something narrower.]"
            ));
        }
        Ok(Output {
            gave: Gave::Counted { count: found.len() },
            ..Output::from(names.join("\n"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::run;

    #[test]
    fn files_are_found_by_name() {
        let work = tempfile::tempdir().unwrap();
        for name in [
            "a.rs",
            "src/b.rs",
            "src/deep/c.rs",
            "src/d.md",
            ".git/e.rs",
            "built/f.rs",
        ] {
            files::write(&work.path().join(name), "").unwrap();
        }
        files::write(&work.path().join("built/.gitignore"), "*").unwrap();
        let tool = Glob {
            work: work.path().into(),
        };
        let glob = |given| run(&tool, given);
        let all = glob(json!({ "pattern": "*.rs" })).unwrap();
        assert_eq!(all, "a.rs\nsrc/b.rs\nsrc/deep/c.rs");
        assert_eq!(
            glob(json!({ "pattern": "**/*" })).unwrap(),
            "a.rs\nsrc/b.rs\nsrc/d.md\nsrc/deep/c.rs"
        );
        assert_eq!(glob(json!({ "pattern": "*.{md,py}" })).unwrap(), "src/d.md");
        assert_eq!(glob(json!({ "pattern": "!*.rs" })).unwrap(), "src/d.md");
        let some = glob(json!({ "pattern": "deep/*", "path": "src" })).unwrap();
        assert_eq!(some, "src/deep/c.rs");
        assert_eq!(
            glob(json!({ "pattern": "*.py" })).unwrap(),
            "No file has such a name."
        );
        assert!(glob(json!({ "pattern": "*", "path": "a.rs" })).is_err());
    }
}
