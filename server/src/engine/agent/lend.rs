//! Lends the tools of Fennec to an agent.

use fennec_core::mcp::Lent;
use fennec_engine::protocol::{Report, Returned};
use serde_json::Value;

use crate::engine::Hear;

/// Has a lent tool used. One that was not lent is not: the model can ask for anything.
pub fn used(tool: &str, args: &Value, lent: &[Lent], hear: &mut Hear) -> Returned {
    let given = lent
        .iter()
        .any(|one| one.name == tool)
        .then(|| {
            hear(Report::Call {
                tool: tool.into(),
                args: args.as_object().cloned().unwrap_or_default(),
            })
        })
        .flatten();
    given
        .and_then(|given| serde_json::from_value(given).ok())
        .unwrap_or_else(|| Returned {
            text: format!("{tool} gave no answer."),
            failed: true,
            ..Returned::default()
        })
}
