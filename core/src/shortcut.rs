//! A message that starts with `#` and one of these names goes somewhere else than to the agent of the session.

/// Where a message goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    /// To a new session.
    Session,
    /// To a new session, under this one.
    Sub,
    /// In the tasks of the project.
    Task,
    /// In what the next sessions are told.
    Remember,
}

impl Shortcut {
    /// All of them, as they are listed.
    pub const ALL: [Self; 4] = [Self::Session, Self::Sub, Self::Task, Self::Remember];

    /// What is typed after the sign.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Session => "session",
            Self::Sub => "sub",
            Self::Task => "task",
            Self::Remember => "remember",
        }
    }

    /// What it does.
    pub const fn what(self) -> &'static str {
        match self {
            Self::Session => "Start a new session with this",
            Self::Sub => "Same, under this session",
            Self::Task => "Add this to the tasks, and stay here",
            Self::Remember => "Keep this for your next sessions",
        }
    }

    /// What to write after it.
    pub const fn expects(self) -> &'static str {
        match self {
            Self::Session | Self::Sub => "what to do there",
            Self::Task => "what to do later",
            Self::Remember => "the fact, or me: the fact, or a subject: the fact",
        }
    }

    /// Where a message goes, and what goes there. `None` for the agent: a title, `#536` or any other word is for it.
    pub fn of(typed: &str) -> Option<(Self, &str)> {
        let rest = typed.trim_start().strip_prefix('#')?;
        let (name, what) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let goes = Self::ALL.into_iter().find(|one| one.name() == name)?;
        Some((goes, what.trim()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_name_right_after_the_sign_sends_elsewhere() {
        for goes in Shortcut::ALL {
            let typed = format!("#{} do it\nwell ", goes.name());
            assert_eq!(Shortcut::of(&typed), Some((goes, "do it\nwell")));
        }
        assert_eq!(Shortcut::of("#task"), Some((Shortcut::Task, "")));
    }

    #[test]
    fn anything_else_is_for_the_agent() {
        for typed in [
            "",
            "#",
            "# task",
            "## task",
            "#536",
            "#tasks x",
            "#Task x",
            "a #task x",
            "/task x",
        ] {
            assert_eq!(Shortcut::of(typed), None, "{typed}");
        }
    }
}
