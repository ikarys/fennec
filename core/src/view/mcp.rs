//! The settings of the MCP servers: how each one is, and what the agent can do with it.

use serde::Serialize;

use crate::mcp::Server;
use crate::text::{kilo, plural};

/// The part of the settings screen about MCP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct McpView {
    /// The servers, in the order they were added.
    pub servers: Vec<McpLine>,
    /// The ones of Claude Code that are not here.
    pub found: Vec<String>,
}

/// A server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct McpLine {
    /// What the user calls it.
    pub name: String,
    /// Where it is, without what opens it.
    pub place: String,
    /// Its tools are lent to the agent.
    pub on: bool,
    /// How many are, and what they cost.
    pub note: String,
    /// Why it cannot be used, "" when it can.
    pub trouble: String,
    /// What it can do.
    pub tools: Vec<McpTool>,
}

/// Something a server can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct McpTool {
    /// What the server calls it.
    pub name: String,
    /// What it does, in the words of the server.
    pub about: String,
    /// It does not say that it changes nothing.
    pub acts: bool,
    /// The agent has it, when the server is on.
    pub on: bool,
}

impl McpLine {
    /// The line of a server. `trouble` is what went wrong the last time it was asked.
    pub fn of(server: &Server, trouble: &str) -> Self {
        let loans: Vec<_> = server.loans().collect();
        let written = loans
            .iter()
            .filter_map(|(_, loan)| serde_json::to_string(&loan.lent).ok());
        // Four characters for a token, near enough to choose by.
        let tokens = written
            .map(|text| text.chars().count())
            .sum::<usize>()
            .div_ceil(4);
        Self {
            name: server.name.clone(),
            place: server.reach.place(),
            on: server.on,
            note: match (server.on, loans.len()) {
                (false, _) => "Off".into(),
                (_, 0) => format!("None of {} on", plural(server.tools.len(), "tool")),
                (_, on) => format!(
                    "{on} of {} on: about {} tokens in every request",
                    plural(server.tools.len(), "tool"),
                    kilo(tokens as u64)
                ),
            },
            trouble: trouble.into(),
            tools: server
                .tools
                .iter()
                .map(|tool| McpTool {
                    name: tool.name.clone(),
                    about: tool.about.clone(),
                    acts: !tool.reads,
                    on: server.lends(tool),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::mcp::{Reach, Tool};

    #[test]
    fn a_line_says_what_is_lent_and_what_it_costs() {
        let tool = |name: &str, reads| Tool {
            name: name.into(),
            about: "Does it.".into(),
            takes: json!({}),
            reads,
        };
        let reach = Reach::Command {
            command: "box".into(),
            args: Vec::new(),
            env: [("TOKEN".into(), "hush".into())].into(),
        };
        let mut server = Server::new("box".into(), reach);
        assert_eq!(McpLine::of(&server, "").note, "None of 0 tools on");
        server.tools = vec![tool("look", true), tool("drop", false)];
        let line = McpLine::of(&server, "late");
        assert_eq!(
            line.note,
            "1 of 2 tools on: about 16 tokens in every request"
        );
        assert_eq!((line.tools[0].on, line.tools[0].acts), (true, false));
        assert_eq!((line.tools[1].on, line.tools[1].acts), (false, true));
        assert_eq!(line.trouble, "late");
        assert!(!serde_json::to_string(&line).unwrap().contains("hush"));
        server.on = false;
        assert_eq!(McpLine::of(&server, "").note, "Off");
    }
}
