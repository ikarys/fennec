//! What the agent loop needs from the outside world, as traits: the model,
//! the session log and the tools. Adapters implement them; the loop never
//! sees HTTP, SQL or processes.

use crate::domain::agent::CommandAccess;
use crate::domain::event::{DoneReason, Event, OutputStream, ToolCall, ToolResult};
use crate::domain::mcp::McpServer;
use crate::domain::preferences::ReasoningEffort;
use serde_json::Value;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

pub use llm_providers_connector::Delta;

pub struct Request<'a> {
    pub system_prompt: &'a str,
    pub messages: &'a [Value],
    pub tools: &'a Value,
    pub max_tokens: u32,
    /// Sent as `reasoning_effort` when set; `None` omits the field.
    pub reasoning_effort: Option<ReasoningEffort>,
    /// Checked on every streamed line: the stream ends with "Aborted".
    pub stop: &'a AtomicBool,
    /// The session this prompt belongs to, empty for a one-off call: a local
    /// endpoint serves a session's rounds back to back so its prefix stays
    /// cached (`llm::ModelGate`).
    pub session: &'a str,
}

#[derive(Debug, Default, PartialEq)]
pub struct Completion {
    pub content: String,
    pub thinking: String,
    pub tool_calls: Vec<ToolCall>,
    pub finish_reason: String,
    pub prompt_tokens: u64,
    /// The part of the prompt served from the server's cache.
    pub cached_tokens: u64,
    pub completion_tokens: u64,
}

/// The language model behind the loop (adapter: `llm::OpenAiClient`; tests
/// use a scripted model).
pub trait Model {
    fn name(&self) -> &str;
    fn stream(&self, req: &Request, on: &mut dyn FnMut(Delta)) -> Result<Completion, String>;
    /// `session`'s turn ended: an adapter keeping the model for it lets the
    /// other sessions in.
    fn release(&self, _session: &str) {}
}

/// The session's append-only event log (adapter: `store::SqliteStore`).
pub trait EventLog {
    /// Appends `event`, returns its sequence number in the session.
    fn append(&self, session_id: &str, event: &Event) -> Result<u64, String>;
    fn events(&self, session_id: &str) -> Result<Vec<Event>, String>;

    /// The model's window: what a round folds. From the last `context.compacted` on, the cut
    /// included, so `model_view` gives on it what it gives on the whole log.
    fn window(&self, session_id: &str) -> Result<Vec<Event>, String> {
        let mut events = self.events(session_id)?;
        if let Some(i) = events
            .iter()
            .rposition(|event| matches!(event, Event::ContextCompacted { .. }))
        {
            events.drain(..i);
        }
        Ok(events)
    }

    /// Only the events of `kinds`, in log order: for the folds that read a few kinds over the
    /// whole session.
    fn events_of(&self, session_id: &str, kinds: &[&str]) -> Result<Vec<Event>, String> {
        Ok(self
            .events(session_id)?
            .into_iter()
            .filter(|event| kinds.contains(&event.kind()))
            .collect())
    }
}

/// What the human's rules say about one tool call, and what it was about (the command,
/// the path, the tool name) for the log.
pub struct RuleCheck<'r> {
    pub decision: rules::Decision<'r>,
    pub subject: String,
    pub proposal: Option<rules::Proposal>,
    /// Set when the call is a command to run outside the sandbox.
    pub host: Option<HostAsk>,
}

/// What the human is asked about a command to run outside the sandbox.
#[derive(Debug, Clone, PartialEq)]
pub struct HostAsk {
    /// Why the model says it needs the host; none for a listed program it did not flag.
    pub reason: Option<String>,
    /// Only "once" or "never": the model could rewrite what the command runs,
    /// or the command is an irreversible act.
    pub once_only: bool,
    /// The irreversible act the command performs on a shared system, when it
    /// is one: asked each time.
    pub irreversible: Option<String>,
}

#[cfg(test)]
impl RuleCheck<'_> {
    /// No rule applies: the call runs (the test doubles' answer).
    pub fn allowed() -> Self {
        RuleCheck {
            decision: rules::Decision::Allow(None),
            subject: String::new(),
            proposal: None,
            host: None,
        }
    }
}

/// The tools a model can call (adapter: `tools::LocalTools`, on the host).
/// `access` is what the calling agent's commands may do to the workdir.
pub trait Toolbox {
    /// OpenAI-compatible tool definitions.
    fn definitions(&self) -> Value;
    /// Runs one call; never fails, errors are results the model reads.
    fn execute(
        &self,
        name: &str,
        args: &Value,
        access: CommandAccess,
        stop: &AtomicBool,
        on_output: &mut dyn FnMut(OutputStream, &str),
    ) -> ToolResult;
    /// Runs a call the human approved once: the rules' path guard lets this one call reach
    /// outside the workdir. The default runs it as `execute` does.
    fn execute_approved(
        &self,
        name: &str,
        args: &Value,
        access: CommandAccess,
        stop: &AtomicBool,
        on_output: &mut dyn FnMut(OutputStream, &str),
    ) -> ToolResult {
        self.execute(name, args, access, stop, on_output)
    }
    /// The human's rules on this call, decided before it runs. No default: a
    /// toolbox that forgot the rules would run every call unchecked.
    fn check_rules(&self, name: &str, args: &Value) -> RuleCheck<'_>;
    /// Whether `mcp_tools` and `mcp_call` are declared: true as soon as the
    /// human configured an MCP server, active or not, so a toggle never changes
    /// the frozen tool list.
    fn offers_mcp(&self) -> bool {
        false
    }
    /// The session's active MCP servers, listed to the model by the catalog
    /// notice.
    fn mcp_servers(&self) -> &[McpServer] {
        &[]
    }
}

/// What an agent node run in a child session reports back.
pub struct AgentRun {
    pub reason: DoneReason,
    /// the agent's last text
    pub text: String,
}

/// Child sessions for `fresh` agent nodes and parallel branches (adapter:
/// web; tests use a double). Sync: parallel branches call it from threads.
pub trait ChildSessions: Sync {
    /// Creates a child session of `parent_session_id`; returns its id.
    fn create(&self, parent_session_id: &str, title: &str) -> Result<String, String>;
    /// Sends `prompt` to agent `agent_id` in that child session and runs the
    /// loop to the end of its turn. Calling it again continues the same session.
    fn send(
        &self,
        child_session_id: &str,
        agent_id: &str,
        prompt: &str,
        stop: &AtomicBool,
    ) -> Result<AgentRun, String>;
    /// The child's last turn: how it ended and the agent's output, for a
    /// resumed node whose child the human answered.
    fn last_run(&self, child_session_id: &str) -> Result<AgentRun, String>;
}

/// How a workflow shell node ended.
pub struct CommandRun {
    /// None when it timed out, was stopped or could not start
    pub exit_code: Option<i32>,
    pub stopped: bool,
    /// stdout then stderr
    pub output: String,
}

/// Runs a workflow's shell nodes in the working directory (adapter:
/// tools::LocalTools, the process runner of run_command).
pub trait Commands: Sync {
    fn run(&self, command: &str, timeout: Duration, stop: &AtomicBool) -> CommandRun;
}

/// The diff of the files a run changed, for the prompts of the nodes that
/// judge them (`{{diff}}`). Empty when nothing can be diffed.
pub trait Changes: Sync {
    fn diff(&self, files: &[String]) -> String;
}
