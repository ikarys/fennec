//! Names the irreversible act a command performs on a shared system (infrastructure,
//! a cluster, a release), so that the act stays the human's decision each time.
//!
//! It classifies by program name and words, and fails closed: an option value is read
//! like any word, a tool named after a shell keyword or a wrapper is still the program.
//! It does not see a script, an alias, a variable, a `make` target, a command quoted as
//! one word (`eval "…"`, `ssh host "…"`), or a cloud CLI.

use rules::segments;

/// The irreversible act `command` performs on a shared system, as
/// "<program> <verb>" (`terraform apply`, `kubectl rollout restart`); None when no segment is one.
pub fn act(command: &str) -> Option<String> {
    segments(command)
        .iter()
        .find_map(|segment| segment_act(segment))
}

struct Tool {
    programs: &'static [&'static str],
    /// Subcommands that only read: first after the program, they clear the segment.
    reads: &'static [&'static str],
    /// Verbs that act on their own.
    verbs: &'static [&'static str],
    /// Subcommands that act only with one of their verbs: `state rm`, `rollout restart`.
    groups: &'static [(&'static str, &'static [&'static str])],
}

const TOOLS: [Tool; 5] = [
    Tool {
        programs: &["terraform", "tofu", "terragrunt"],
        reads: &["plan", "show", "validate", "output"],
        verbs: &[
            "apply",
            "destroy",
            "import",
            "taint",
            "untaint",
            "force-unlock",
        ],
        groups: &[
            ("state", &["rm", "mv", "push", "replace-provider"]),
            ("workspace", &["delete"]),
        ],
    },
    Tool {
        programs: &["kubectl"],
        reads: &[
            "get",
            "describe",
            "logs",
            "top",
            "explain",
            "diff",
            "events",
            "wait",
            "version",
            "api-resources",
            "api-versions",
            "cluster-info",
        ],
        verbs: &[
            "apply",
            "create",
            "delete",
            "replace",
            "patch",
            "edit",
            "scale",
            "autoscale",
            "drain",
            "cordon",
            "uncordon",
            "taint",
            "label",
            "annotate",
            "set",
            "expose",
            "run",
        ],
        groups: &[
            ("rollout", &["restart", "undo", "pause", "resume"]),
            ("auth", &["reconcile"]),
            ("certificate", &["approve", "deny"]),
        ],
    },
    Tool {
        programs: &["helm"],
        reads: &[
            "get", "list", "ls", "status", "history", "show", "template", "lint", "search", "diff",
            "version",
        ],
        verbs: &[
            "install",
            "upgrade",
            "uninstall",
            "delete",
            "rollback",
            "push",
        ],
        groups: &[],
    },
    Tool {
        programs: &["flux"],
        reads: &[
            "get", "logs", "events", "diff", "check", "version", "tree", "trace", "stats",
            "export", "build",
        ],
        verbs: &[
            "reconcile",
            "suspend",
            "resume",
            "delete",
            "create",
            "bootstrap",
            "install",
            "uninstall",
            "push",
        ],
        groups: &[],
    },
    Tool {
        programs: &["argocd"],
        reads: &[],
        verbs: &[
            "sync",
            "delete",
            "rollback",
            "set",
            "unset",
            "create",
            "patch",
            "run",
            "add",
            "rm",
            "terminate-op",
            "patch-resource",
            "delete-resource",
        ],
        groups: &[],
    },
];

/// A tool named anywhere in the segment is read as the program: a shell keyword or a
/// wrapper the splitter leaves in place (`then`, `do`, `!`, `eval`, `watch`) hides nothing.
fn segment_act(segment: &[String]) -> Option<String> {
    segment.iter().enumerate().find_map(|(at, word)| {
        let program = basename(word);
        let tool = TOOLS.iter().find(|tool| tool.programs.contains(&program))?;
        tool_act(tool, program, &segment[at + 1..])
    })
}

/// The act among the words that follow the tool's name.
fn tool_act(tool: &Tool, program: &str, words: &[String]) -> Option<String> {
    if tool.reads.contains(&words.first()?.as_str()) {
        return None;
    }
    for (index, word) in words.iter().enumerate() {
        if word.starts_with('-') {
            continue;
        }
        if tool.verbs.contains(&word.as_str()) {
            return Some(format!("{program} {word}"));
        }
        let Some((group, verbs)) = tool.groups.iter().find(|(group, _)| group == word) else {
            continue;
        };
        let verb = words[index + 1..]
            .iter()
            .find(|later| !later.starts_with('-') && verbs.contains(&later.as_str()));
        match verb {
            Some(verb) => return Some(format!("{program} {group} {verb}")),
            // First after the program, a group without one of its verbs reads:
            // `state list`, `rollout status`.
            None if index == 0 => return None,
            None => {}
        }
    }
    None
}

fn basename(program: &str) -> &str {
    program.rsplit_once('/').map_or(program, |(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::act;

    #[test]
    fn an_act_is_named_by_its_program_and_verb() {
        for (command, expected) in [
            ("terraform apply", "terraform apply"),
            ("terraform -chdir=envs/prod apply tfplan", "terraform apply"),
            ("tofu destroy -auto-approve", "tofu destroy"),
            ("terragrunt run-all apply", "terragrunt apply"),
            ("terraform state rm aws_instance.web", "terraform state rm"),
            (
                "terraform workspace delete staging",
                "terraform workspace delete",
            ),
            ("kubectl -n prod delete pod web-0", "kubectl delete"),
            (
                "kubectl --context prod -n web scale deploy/web --replicas=0",
                "kubectl scale",
            ),
            (
                "kubectl rollout restart deploy/web",
                "kubectl rollout restart",
            ),
            (
                "kubectl auth reconcile -f rbac.yaml",
                "kubectl auth reconcile",
            ),
            ("helm upgrade --install web ./chart", "helm upgrade"),
            ("flux reconcile kustomization apps", "flux reconcile"),
            ("argocd app sync web", "argocd sync"),
        ] {
            assert_eq!(act(command).as_deref(), Some(expected), "{command}");
        }
    }

    #[test]
    fn wrappers_lists_and_paths_do_not_hide_the_act() {
        for command in [
            "sudo terraform apply",
            "env TF_VAR_x=1 terraform apply",
            "sh -c 'kubectl delete ns web'",
            "timeout 600 helm uninstall web",
            "/usr/local/bin/terraform apply",
            "terraform plan -out=tfplan && terraform apply tfplan",
            "echo web-0 | xargs kubectl delete pod",
            "if true; then terraform apply; fi",
            "for pod in a b; do kubectl delete pod $pod; done",
            "! helm uninstall web",
            "watch kubectl delete pod web-0",
            "env -i terraform apply",
            "eval terraform apply",
            "ssh bastion terraform apply",
        ] {
            assert!(act(command).is_some(), "{command}");
        }
    }

    #[test]
    fn reading_commands_are_no_act() {
        for command in [
            "terraform plan",
            "terraform plan -destroy",
            "terraform state list",
            "terraform workspace select prod",
            "terraform show tfplan",
            "kubectl get pods -n prod",
            "kubectl describe pod delete",
            "kubectl rollout status deploy/web",
            "kubectl auth can-i delete pods",
            "kubectl logs deploy/web",
            "helm list -A",
            "helm diff upgrade web ./chart",
            "helm template web ./chart",
            "flux get kustomizations",
            "argocd app diff web",
            "argocd app get web",
            "kubectl -n argocd get pods",
            "helm list -n flux",
            "cd infra/terraform",
            "ls",
            "git push",
        ] {
            assert_eq!(act(command), None, "{command}");
        }
    }

    #[test]
    fn a_doubtful_command_is_the_act() {
        assert_eq!(
            act("kubectl --cache-dir get delete pod web-0").as_deref(),
            Some("kubectl delete"),
            "kubectl --cache-dir get delete pod web-0"
        );
        assert_eq!(
            act("kubectl apply --dry-run=client -f web.yaml").as_deref(),
            Some("kubectl apply"),
            "kubectl apply --dry-run=client -f web.yaml"
        );
        assert_eq!(
            act("echo terraform apply").as_deref(),
            Some("terraform apply"),
            "echo terraform apply"
        );
    }
}
