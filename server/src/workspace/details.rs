//! What there is to see of each step of a conversation, one file each: read only when the user opens the step.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use fennec_core::step::Detail;

use crate::store::write;

/// The folder of these files. The agent never sees it.
#[derive(Debug, Clone)]
pub struct Details(pub PathBuf);

impl Details {
    /// Keeps what there is to see of a step.
    pub fn keep(&self, step: u64, detail: &Detail) -> io::Result<()> {
        fs::create_dir_all(&self.0)?;
        write(&self.file(step), detail)
    }

    /// What there is to see of a step, `None` when nothing was kept.
    pub fn read(&self, step: u64) -> Option<Detail> {
        serde_json::from_slice(&fs::read(self.file(step)).ok()?).ok()
    }

    /// Drops what no step of the log leads to any more.
    pub fn tidy(&self, kept: &HashSet<u64>) -> io::Result<()> {
        if !self.0.exists() {
            return Ok(());
        }
        for entry in fs::read_dir(&self.0)?.flatten() {
            let path = entry.path();
            if number(&path).is_none_or(|step| !kept.contains(&step)) {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    /// The file of a step.
    fn file(&self, step: u64) -> PathBuf {
        self.0.join(format!("{step}.json"))
    }
}

/// The step a file is about.
fn number(path: &Path) -> Option<u64> {
    let named = path.extension().is_some_and(|end| end == "json");
    path.file_stem()?.to_str()?.parse().ok().filter(|_| named)
}

#[cfg(test)]
mod tests {
    use fennec_core::step::Form;

    use super::*;

    #[test]
    fn a_detail_is_kept_as_long_as_its_step() {
        let dir = tempfile::tempdir().unwrap();
        let details = Details(dir.path().join("steps"));
        details.tidy(&HashSet::new()).unwrap();
        let detail = Detail::new(Form::Diff, "+a");
        for step in [1, 2] {
            details.keep(step, &detail).unwrap();
        }
        details.tidy(&HashSet::from([2])).unwrap();
        assert_eq!((details.read(1), details.read(2)), (None, Some(detail)));
    }
}
