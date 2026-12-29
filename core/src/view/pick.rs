//! One line of a list to choose from.

use serde::Serialize;

/// Something to choose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pick {
    /// What is sent back.
    pub value: String,
    /// In words.
    pub label: String,
    /// It is chosen.
    pub on: bool,
    /// It cannot be chosen now.
    pub off_limits: bool,
}

impl Pick {
    /// A choice that can be made.
    pub(crate) fn new(value: impl Into<String>, label: impl Into<String>, on: bool) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            on,
            off_limits: false,
        }
    }
}
