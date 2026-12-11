use crate::domain::conversation::render_tool_result;
use crate::domain::event::{AskType, Event};
use std::io::Write;

/// Renders events as a terminal transcript: answer text plain, thinking
/// and tool output dimmed; `quiet` drops the thinking.
#[derive(Default)]
pub struct Transcript {
    quiet: bool,
    in_thinking: bool,
    /// Tool output may stop mid-line; the result mark then starts a new one.
    output_open: bool,
}

impl Transcript {
    pub fn new(quiet: bool) -> Self {
        Self {
            quiet,
            ..Self::default()
        }
    }

    pub fn print(&mut self, event: &Event) {
        const DIM: &str = "\x1b[2m";
        const RESET: &str = "\x1b[0m";
        if self.quiet && matches!(event, Event::MessageThinking { .. }) {
            return;
        }
        let mut out = std::io::stdout().lock();
        if self.in_thinking && !matches!(event, Event::MessageThinking { .. }) {
            self.in_thinking = false;
            let _ = writeln!(out, "{RESET}");
        }
        let _ = match event {
            Event::MessageStart {
                role,
                content,
                attachments,
                ..
            } if !attachments.is_empty() => {
                let mut result = if let Some(c) = content {
                    writeln!(out, "\n\x1b[1m{role}>\x1b[0m {c}")
                } else {
                    writeln!(out, "\n\x1b[1m{role}>\x1b[0m")
                };
                if result.is_ok() {
                    for attachment in attachments {
                        result = writeln!(
                            out,
                            "{DIM}[image: {}, {} bytes]",
                            attachment.filename, attachment.size
                        );
                        if result.is_err() {
                            break;
                        }
                    }
                }
                result
            }
            // The agent's prompt is fennec's, not the human's: show the mode only.
            Event::MessageStart {
                metadata: Some(meta),
                ..
            } => writeln!(out, "\n— {} mode", meta.name),
            Event::MessageStart {
                role,
                content: Some(c),
                ..
            } => writeln!(out, "\n\x1b[1m{role}>\x1b[0m {c}"),
            Event::MessageStart { role, .. } => writeln!(out, "\n\x1b[1m{role}>\x1b[0m"),
            Event::MessageDelta { content, .. } => write!(out, "{content}"),
            Event::MessageThinking { content, .. } => {
                let start = if self.in_thinking { "" } else { DIM };
                self.in_thinking = true;
                write!(out, "{start}{content}")
            }
            Event::ToolCall { tool_call, .. } => {
                writeln!(out, "\n▸ {} {}", tool_call.name, tool_call.arguments)
            }
            Event::ToolOutput { content, .. } => {
                self.output_open = !content.ends_with('\n');
                write!(out, "{DIM}{content}{RESET}")
            }
            Event::ToolResult { result, .. } => {
                let text = render_tool_result(result);
                let first = text.lines().next().unwrap_or("");
                let mark = if result.success { "✓" } else { "✗" };
                if std::mem::take(&mut self.output_open) {
                    let _ = writeln!(out);
                }
                writeln!(out, "{mark} {first} ({} ms)", result.duration_ms)
            }
            Event::ToolUndone { path, .. } => writeln!(out, "↶ undone: {path}"),
            Event::ShellRan {
                command, output, ..
            } => writeln!(out, "\n$ {command}\n{output}"),
            Event::ContextCompacted {
                before_tokens,
                after_tokens,
                ..
            } => writeln!(
                out,
                "\n— context compacted: {before_tokens} → ~{after_tokens} tokens"
            ),
            Event::ChatAskUser {
                question,
                ask_type,
                options,
                ..
            } => {
                let mut result = writeln!(out, "\n? {question}");
                if result.is_ok() {
                    match ask_type {
                        AskType::Confirm => {
                            result = writeln!(out, "  (yes/no)");
                        }
                        AskType::Choice => {
                            for (i, opt) in options.iter().flatten().enumerate() {
                                let desc = match &opt.description {
                                    Some(d) => format!(" — {d}"),
                                    None => String::new(),
                                };
                                result =
                                    writeln!(out, "  {}. {label}{desc}", i + 1, label = opt.label);
                                if result.is_err() {
                                    break;
                                }
                            }
                        }
                        AskType::Text => {}
                    }
                }
                result
            }
            Event::ChatError { error, .. } => writeln!(out, "\n\x1b[31merror: {error}\x1b[0m"),
            Event::ChatDone { reason, .. } => writeln!(out, "\n— {reason}"),
            Event::SessionInitialized { .. }
            | Event::MessageDone { .. }
            | Event::TurnSnapshot { .. }
            | Event::ContextState { .. }
            | Event::RunningChanged { .. }
            // The reminder that follows names the mode.
            | Event::ModeChanged { .. }
            | Event::ModelChanged { .. }
            | Event::EffortChanged { .. }
            | Event::SessionRewound { .. }
            | Event::SessionNameGenerated { .. }
            // The CLI does not run workflows or integrate.
            | Event::WorkflowStarted { .. }
            | Event::WorkflowNodeStarted { .. }
            | Event::WorkflowNodeFinished { .. }
            | Event::WorkflowPaused { .. }
            | Event::WorkflowPauseRequested { .. }
            | Event::WorkflowResumed { .. }
            | Event::WorkflowHumanAsked { .. }
            | Event::WorkflowFinished { .. }
            | Event::CriteriaSet { .. }
            | Event::CriteriaProposed { .. }
            | Event::CriteriaPreflight { .. }
            | Event::CriterionUpdated { .. }
            | Event::IntegrationApplied { .. }
            | Event::AuditTasksCreated { .. }
            | Event::DecisionRecorded { .. }
            | Event::TaskProposed { .. }
            | Event::TaskAccepted { .. }
            | Event::PlanProposed { .. }
            | Event::ReportSubmitted { .. }
            | Event::AgentSuggested { .. }
            | Event::RuleBlocked { .. }
            | Event::RuleApprovalRequested { .. }
            | Event::RuleApprovalAnswered { .. }
            | Event::WaiverRequested { .. }
            | Event::WaiverAnswered { .. }
            | Event::QueueAdded { .. }
            | Event::QueueDrained { .. }
            | Event::QueueCancelled { .. }
            | Event::AgentsMdWritten { .. }
            | Event::ArchitectureRulesAdded { .. }
            | Event::UnderstandingStarted { .. }
            | Event::WorktreeDiscarded { .. }
            | Event::TestsApproved { .. }
            | Event::McpDisabled { .. } => Ok(()),
        };
        let _ = out.flush();
    }
}
