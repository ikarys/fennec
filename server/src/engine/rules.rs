//! The standing rules the model is given, whatever the engine.

use fennec_core::prompts;

use crate::engine::model::Model;
use crate::engine::sandbox::Sandbox;

/// The rules, with what is true of this model and of this machine.
pub fn standing(model: &Model, sandbox: &Sandbox) -> String {
    let Model { url, id } = model;
    let rules = prompts::fill(
        prompts::RULES,
        &[("url", url), ("model", id), ("props", &model.props_url())],
    );
    if sandbox.has_browser() {
        rules + prompts::LOOK_RULES
    } else {
        rules
    }
}
