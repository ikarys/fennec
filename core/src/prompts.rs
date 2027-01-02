//! What Fennec says to the model. The texts live in `prompts/*.md`; `<<name>>` marks a value to fill in.

/// Asks for the plan of a work: goal, proof, questions, tasks.
pub const FRAME: &str = include_str!("../prompts/frame.md");
/// Added to a message sent while a plan waits for the user's approval.
pub const PLAN_NOTE: &str = include_str!("../prompts/plan_note.md");
/// Added to a message sent while a finished work waits for the user.
pub const RESULT_NOTE: &str = include_str!("../prompts/result_note.md");
/// Asks for one version of the lines that the user and the agent both changed.
pub const TOGETHER: &str = include_str!("../prompts/together.md");
/// Hands one task over.
pub const TASK: &str = include_str!("../prompts/task.md");
/// Tells an agent of the factory who it is, before the task it is handed.
pub const MEMBER: &str = include_str!("../prompts/member.md");
/// Tells the agent of a session who it is from now on, with the message of the user.
pub const HOST: &str = include_str!("../prompts/host.md");
/// Tells it that it is itself again.
pub const HOST_LEFT: &str = include_str!("../prompts/host_left.md");
/// Added to what asks for a plan, when a team will do the work.
pub const FLOW: &str = include_str!("../prompts/flow.md");
/// Tells the agent of a session what a team did while it was away.
pub const DEBRIEF: &str = include_str!("../prompts/debrief.md");
/// Tells the agent what the user ran on their machine.
pub const RAN: &str = include_str!("../prompts/ran.md");
/// Asks a fresh reader whether a work holds what it claims.
pub const REVIEW: &str = include_str!("../prompts/review.md");
/// Asks a fresh reader to sort the notes of a work made of several tasks.
pub const CLOSE: &str = include_str!("../prompts/close.md");
/// Asks a fresh reader what the user no longer has.
pub const LOSS: &str = include_str!("../prompts/loss.md");
/// Asks a fresh reader for a commit proposal.
pub const COMMIT: &str = include_str!("../prompts/commit.md");
/// Hands what was said to an engine that does not know the conversation.
pub const PAST: &str = include_str!("../prompts/past.md");
/// Tells the agent what the user says while it works.
pub const MIDWAY: &str = include_str!("../prompts/midway.md");
/// The engine's standing rules.
pub const RULES: &str = include_str!("../prompts/rules.md");
/// Among them, how pictures are made, for an engine that has a tool for it.
pub const DRAW_RULES: &str = include_str!("../prompts/draw_rules.md");
/// Among them, what to know of the model when it runs at the user's.
pub const LOCAL_MODEL: &str = include_str!("../prompts/local_model.md");
/// The same, when it is opened by a key or on the Internet.
pub const LENT_MODEL: &str = include_str!("../prompts/lent_model.md");
/// What is said of the model of an agent that is a program of its own.
pub const OUTSIDE_AGENT: &str = include_str!("../prompts/outside_agent.md");
/// More rules, when a browser is there to look at pages.
pub const LOOK_RULES: &str = include_str!("../prompts/look_rules.md");
/// The user's own instructions for a project, after the rules.
pub const GUIDE: &str = include_str!("../prompts/guide.md");

/// The files of the user that are not in the copy, after the rules.
pub const LARGE: &str = include_str!("../prompts/large.md");

/// The skills the agent can read, after the rules.
pub const SKILLS: &str = include_str!("../prompts/skills.md");

/// What the user kept from earlier sessions, after the rules.
pub const MEMORY: &str = include_str!("../prompts/memory.md");

/// Looks for what to keep in earlier sessions.
pub const LEARN: &str = include_str!("../prompts/learn.md");

/// Has a task of the user made ready for the agent who will do it, and nothing else.
pub const REFINE: &str = include_str!("../prompts/refine.md");

/// Fills the `<<name>>` marks of a prompt. What is filled in is never read again for marks.
pub fn fill(prompt: &str, values: &[(&str, &str)]) -> String {
    let (mut out, mut rest) = (String::with_capacity(prompt.len()), prompt);
    while let Some(start) = rest.find("<<") {
        let after = &rest[start + 2..];
        let known = after.find(">>").and_then(|end| {
            values
                .iter()
                .find(|(name, _)| *name == &after[..end])
                .map(|(_, value)| (end, value))
        });
        match known {
            Some((end, value)) => {
                out.push_str(&rest[..start]);
                out.push_str(value);
                rest = &after[end + 2..];
            }
            None => {
                out.push_str(&rest[..start + 2]);
                rest = after;
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_filled_once() {
        assert_eq!(
            fill("a <<x>> << b <<y>>", &[("x", "<<y>>"), ("y", "2")]),
            "a <<y>> << b 2"
        );
    }

    #[test]
    fn every_mark_of_the_prompts_is_known() {
        let names = [
            "today",
            "extra",
            "goal",
            "limits",
            "title",
            "proof",
            "check_line",
            "notes",
            "retry",
            "tasks",
            "summary",
            "said",
            "files",
            "check",
            "done",
            "state",
            "choices",
            "unchecked",
            "diff",
            "asked",
            "authors",
            "log",
            "cut",
            "url",
            "model",
            "props",
            "served",
            "member",
            "brief",
            "flow",
            "steps",
            "parts",
            "settle",
            "name",
            "role",
            "mission",
            "rights",
            "before",
            "fault",
            "verdict",
            "path",
            "guide",
            "draw",
            "known",
            "places",
            "sessions",
        ];
        let values: Vec<_> = names.iter().map(|name| (*name, "")).collect();
        for prompt in [
            FRAME,
            PLAN_NOTE,
            RESULT_NOTE,
            TOGETHER,
            TASK,
            MEMBER,
            HOST,
            HOST_LEFT,
            REVIEW,
            CLOSE,
            LOSS,
            COMMIT,
            PAST,
            RULES,
            DRAW_RULES,
            LOOK_RULES,
            GUIDE,
            LOCAL_MODEL,
            LENT_MODEL,
            MEMORY,
            LEARN,
        ] {
            let filled = fill(prompt, &values);
            assert!(
                !filled.contains("<<"),
                "a mark is left in: {}",
                &filled[..60]
            );
        }
    }
}
