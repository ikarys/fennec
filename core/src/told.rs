//! Which skills the agent is told of: everywhere, and what one project changes to that.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// What the user chose. A skill is told until they say otherwise.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Written")]
pub struct Told {
    /// The names of the ones that are off.
    off: BTreeSet<String>,
    /// For each project that differs, by its folder: the names, and whether they are on there.
    there: BTreeMap<String, BTreeMap<String, bool>>,
}

/// How it may be written: only names, before a project could differ.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    /// The ones that are off, everywhere.
    Names(BTreeSet<String>),
    /// As it is now.
    Whole {
        #[serde(default)]
        off: BTreeSet<String>,
        #[serde(default)]
        there: BTreeMap<String, BTreeMap<String, bool>>,
    },
}

impl From<Written> for Told {
    fn from(written: Written) -> Self {
        let (off, there) = match written {
            Written::Names(off) => (off, BTreeMap::new()),
            Written::Whole { off, there } => (off, there),
        };
        Self { off, there }
    }
}

impl Told {
    /// Whether the agent is told of a skill in a project, "" for the ones nothing was chosen for.
    pub fn tells(&self, project: &str, name: &str) -> bool {
        let there = self.there.get(project).and_then(|there| there.get(name));
        there.copied().unwrap_or_else(|| !self.off.contains(name))
    }

    /// Tells the agent of it in a project, or no more. "" is for all of them, but the ones that differ.
    pub fn tell(&mut self, project: &str, name: &str, on: bool) {
        if project.is_empty() {
            if on {
                self.off.remove(name);
            } else {
                self.off.insert(name.into());
            }
            return;
        }
        let there = self.there.entry(project.into()).or_default();
        if on == self.off.contains(name) {
            there.insert(name.into(), on);
        } else {
            // As everywhere: it follows again.
            there.remove(name);
        }
        self.there.retain(|_, there| !there.is_empty());
    }

    /// The projects where it is not as everywhere.
    pub fn differs(&self, name: &str) -> Vec<&str> {
        let usual = self.tells("", name);
        let apart = |there: &BTreeMap<String, bool>| there.get(name).is_some_and(|on| *on != usual);
        let found = self.there.iter().filter(|(_, there)| apart(there));
        found.map(|(project, _)| project.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_differs_until_it_is_as_everywhere_again() {
        let mut told = Told::default();
        told.tell("", "unity", false);
        told.tell("/game", "unity", true);
        assert!(told.tells("/game", "unity") && !told.tells("/shop", "unity"));
        assert_eq!(told.differs("unity"), ["/game"]);
        told.tell("/game", "unity", false);
        assert!(!told.tells("/game", "unity") && told.there.is_empty());
    }

    #[test]
    fn what_was_written_before_is_read() {
        let read = |text: &str| serde_json::from_str::<Told>(text).unwrap();
        assert!(!read(r#"["adr"]"#).tells("/shop", "adr"));
        let mut told = read("[]");
        told.tell("/shop", "adr", false);
        assert_eq!(read(&serde_json::to_string(&told).unwrap()), told);
    }
}
