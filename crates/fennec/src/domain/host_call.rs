//! Classifies a `run_command` call as a host call and extracts its reason.

use crate::domain::irreversible;
use rules::segments;
use serde_json::Value;

pub const HOST_PROGRAMS: [&str; 5] = ["ssh", "scp", "rsync", "kubectl", "gh"];
pub const HOST_GIT_VERBS: [&str; 2] = ["push", "commit"];

/// True when the call must run outside the sandbox: either the model flagged it
/// with `host: true`, the command performs an irreversible act on a shared system, or a
/// segment invokes a host program or a host git verb.
pub fn is_host_call(args: &Value) -> bool {
    if args.get("host").and_then(Value::as_bool) == Some(true) {
        return true;
    }
    let Some(command) = args.get("command").and_then(Value::as_str) else {
        return false;
    };
    irreversible::act(command).is_some()
        || segments(command)
            .iter()
            .any(|segment| segment_is_host(segment))
}

/// The model's one-sentence justification, flattened to a single line and
/// capped at 500 characters; `None` when absent or blank.
pub fn reason(args: &Value) -> Option<String> {
    let raw = args.get("reason").and_then(Value::as_str)?;
    let flattened = raw.replace(['\r', '\n'], " ");
    let trimmed = flattened.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.chars().take(500).collect())
}

fn segment_is_host(segment: &[String]) -> bool {
    let Some(program) = segment.first() else {
        return false;
    };
    let name = basename(program);
    if HOST_PROGRAMS.contains(&name) {
        return true;
    }
    name == "git" && git_verb(segment).is_some_and(|verb| HOST_GIT_VERBS.contains(&verb))
}

/// The first non-option word after `git`, skipping `-C`/`-c` (which take a
/// value) and any other option.
fn git_verb(words: &[String]) -> Option<&str> {
    let mut rest = words.iter().skip(1);
    while let Some(word) = rest.next() {
        if let Some(flag) = word.strip_prefix('-') {
            if flag == "C" || flag == "c" {
                rest.next();
            }
            continue;
        }
        return Some(word);
    }
    None
}

fn basename(program: &str) -> &str {
    program.rsplit_once('/').map_or(program, |(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::{is_host_call, reason};
    use serde_json::json;

    #[test]
    fn listed_programs_are_host() {
        for command in [
            "ssh nas",
            "sudo kubectl get pods",
            "sh -c 'gh pr list'",
            "git -C x push",
            "/usr/bin/git commit -m x",
        ] {
            assert!(is_host_call(&json!({"command": command})), "{command}");
        }
    }

    #[test]
    fn others_are_not() {
        for command in ["git status", "ls", "echo ssh"] {
            assert!(!is_host_call(&json!({"command": command})), "{command}");
        }
    }

    #[test]
    fn an_irreversible_act_is_host() {
        for command in ["terraform apply", "sudo helm upgrade web ./chart"] {
            assert!(is_host_call(&json!({"command": command})), "{command}");
        }
        for command in ["terraform plan", "helm list"] {
            assert!(!is_host_call(&json!({"command": command})), "{command}");
        }
    }

    #[test]
    fn flag_makes_any_command_host() {
        assert!(is_host_call(&json!({"command": "ls", "host": true})));
    }

    #[test]
    fn reason_is_capped_and_single_line() {
        let long = format!("{}{}{}", "a".repeat(300), "\n", "b".repeat(299));
        let text = reason(&json!({"reason": long})).unwrap();
        assert_eq!(text.chars().count(), 500);
        assert!(!text.contains('\n'));
    }

    #[test]
    fn empty_reason_is_none() {
        assert_eq!(reason(&json!({"reason": "  "})), None);
    }
}
