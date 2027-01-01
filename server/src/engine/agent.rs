//! Agents that are programs of their own, with their own models and the user's own login.

use fennec_core::view::models::Standing;

use crate::models::listed::Served;

/// One of them, as it is now.
#[derive(Debug, Clone)]
pub struct Agent {
    /// What it is known by.
    pub id: &'static str,
    /// What the user calls it.
    pub name: &'static str,
    /// Whether it can work.
    pub standing: Standing,
    /// Its models. They stay known when it cannot work: another one never answers in the place of the chosen one.
    pub models: Vec<Served>,
}
