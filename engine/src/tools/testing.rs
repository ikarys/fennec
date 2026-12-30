//! Uses a tool as the model would.

use serde_json::{Map, Value};

use crate::tools::Tool;
use crate::tools::args::Args;

/// The arguments of a call.
pub fn args(given: Value) -> Args {
    serde_json::from_value::<Map<_, _>>(given).unwrap().into()
}

/// What the model reads of a call.
pub fn run(tool: &dyn Tool, given: Value) -> Result<String, String> {
    tool.run(&args(given)).map(|output| output.text)
}
