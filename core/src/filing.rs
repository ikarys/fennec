//! Whether the files of a session go in its folder with a word of the user, or without.

use serde::{Deserialize, Serialize};

use crate::changes::Change;
use crate::view::pick::Pick;

/// Files that agents outside of the sandbox obey: the user always sees them first.
const OBEYED: [&str; 6] = [
    "agents.md",
    "agents.override.md",
    "claude.md",
    ".claude",
    ".codex",
    "skill.md",
];

/// Who puts the files of a session in its folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Filing {
    /// The user, each time.
    Ask,
    /// Fennec, in this session.
    Session,
    /// Fennec, in every session of this folder.
    Always,
}

impl Filing {
    /// The choices, for the menu.
    pub fn picks(self) -> Vec<Pick> {
        let all = [
            (Self::Ask, "ask", "Changed files: ask me"),
            (
                Self::Session,
                "session",
                "Changed files: accept in this session",
            ),
            (
                Self::Always,
                "always",
                "Changed files: always accept in this folder",
            ),
        ];
        all.map(|(one, value, label)| Pick::new(value, label, one == self))
            .into()
    }
}

/// Whether a file waits for the user whatever they chose.
pub fn waits_anyway(change: &Change) -> bool {
    change.path.split('/').any(obeyed)
}

/// Whether other agents obey what has this name.
pub fn obeyed(name: &str) -> bool {
    OBEYED.contains(&name.to_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::ChangeKind;

    #[test]
    fn what_other_agents_obey_always_waits() {
        let waits = |path: &str| waits_anyway(&Change::new(path, ChangeKind::Added));
        assert!(waits("AGENTS.md") && waits("a/Claude.md") && waits(".claude/commands/x.md"));
        assert!(waits("AGENTS.override.md") && waits(".codex/config.toml"));
        assert!(waits(".agents/skills/x/SKILL.md") && !waits(".agents/STATE.md"));
        assert!(!waits("agents.md.txt") && !waits("src/claude.rs"));
    }

    #[test]
    fn the_menu_shows_what_was_chosen() {
        let on: Vec<bool> = Filing::Session.picks().iter().map(|pick| pick.on).collect();
        assert_eq!(on, [false, true, false]);
    }
}
