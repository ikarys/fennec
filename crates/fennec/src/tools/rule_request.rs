//! Builds the `rules` crate's requests for one tool call and keeps the worst
//! decision: the agent loop only enforces the crate's answer.

use crate::agent::ports::{HostAsk, RuleCheck};
use crate::domain::host_call;
use crate::domain::irreversible;
use crate::domain::protection::Protection;
use crate::tools::path_guard;
use rules::{Access, Decision, Proposal, Request, Rules};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Where a session's calls run: what the rules resolve paths and host grants against.
pub(super) struct Place<'a> {
    pub workdir: &'a Path,
    pub home: Option<&'a str>,
    /// When the session started (ms); a `.git` born after it may be the model's.
    pub session_start: Option<u64>,
}

pub(super) fn check<'r>(
    rules: &'r Rules,
    place: &Place,
    protection: &Protection,
    name: &str,
    args: &Value,
    own_roots: &dyn Fn() -> Vec<PathBuf>,
) -> RuleCheck<'r> {
    let Place {
        workdir,
        home,
        session_start,
    } = *place;
    let mut check = RuleCheck {
        decision: rules.decide(&Request::Tool(name)),
        subject: name.to_string(),
        proposal: Some(rules::proposal(&Request::Tool(name))),
        host: None,
    };
    let mut weigh =
        |decision: Decision<'r>, proposal: Option<Proposal>, subject: &dyn Fn() -> String| {
            let combined = combine(check.decision, decision);
            if combined != check.decision {
                check.decision = combined;
                check.subject = subject();
                check.proposal = proposal;
            }
        };

    let argument = |key: &str| args.get(key).and_then(Value::as_str);
    let mut host = None;
    if name == "run_command"
        && let Some(command) = argument("command")
    {
        if host_call::is_host_call(args) {
            // A cwd that does not resolve inside the workdir is another directory: once-only.
            let cwd = match argument("cwd") {
                None => Some(workdir.to_path_buf()),
                Some(cwd) => path_guard::resolve_in_workdir(workdir, cwd).ok(),
            };
            let irreversible = irreversible::act(command);
            let once_only = irreversible.is_some()
                || cwd.is_none_or(|cwd| {
                    super::host_grant::once_only(command, &cwd, workdir, session_start)
                });
            // A grant covers the plain call in the workdir it was given for, nothing the model
            // could have rewritten since, and never an irreversible act: a once-only call asks
            // even when a grant matches.
            let decision = match rules.decide(&Request::Host(command)) {
                Decision::Allow(Some(_)) if once_only => Decision::Ask(None),
                decision => decision,
            };
            weigh(
                decision,
                Some(rules::proposal(&Request::Host(command))),
                &|| command.to_string(),
            );
            host = Some(HostAsk {
                reason: host_call::reason(args),
                once_only,
                irreversible,
            });
        } else {
            weigh(
                rules.decide(&Request::Command(command)),
                Some(rules::proposal(&Request::Command(command))),
                &|| command.to_string(),
            );
        }
    }

    let access = match name {
        "read_file" => Some(Access::Read),
        "write_file" | "edit_file" => Some(Access::Write),
        _ => None,
    };
    if let Some(access) = access
        && let Some(path) = argument("path")
        && let Some(request) = path_guard::path_request(workdir, home, path, access)
        // A granted waiver is the human's narrower, newer decision for that exact file.
        && !request
            .relative
            .as_deref()
            .is_some_and(|relative| protection.is_exempt(relative))
        // The tool's own folders need no grant for reads.
        && !(matches!(access, Access::Read)
            && request.relative.is_none()
            && in_own_root(path, own_roots))
    {
        weigh(
            rules.decide(&Request::Path(&request)),
            Some(rules::proposal(&Request::Path(&request))),
            &|| {
                request
                    .relative
                    .clone()
                    .unwrap_or_else(|| request.absolute.clone())
            },
        );
    }

    check.host = host;
    check
}

/// True when an absolute path stays inside one of the tool's own roots.
fn in_own_root(path: &str, own_roots: &dyn Fn() -> Vec<PathBuf>) -> bool {
    Path::new(path).is_absolute()
        && own_roots()
            .iter()
            .any(|root| path_guard::resolve_in_workdir(root, path).is_ok())
}

/// `Decision::worst` keeps the left decision on a tie. An explicit rule is
/// more useful in the log than the default, so a tied `Some(rule)` wins over
/// a tied `None`.
fn combine<'r>(current: Decision<'r>, other: Decision<'r>) -> Decision<'r> {
    let worst = current.worst(other);
    if worst == current && !has_rule(current) && has_rule(other) {
        other
    } else {
        worst
    }
}

fn has_rule(decision: Decision) -> bool {
    matches!(
        decision,
        Decision::Allow(Some(_)) | Decision::Ask(Some(_)) | Decision::Block(_)
    )
}

#[cfg(test)]
mod tests {
    use super::{Place, check};
    use crate::domain::id::new_id;
    use crate::domain::protection::Protection;
    use rules::{
        Access, Action, Decision, Origin, Proposal, Rule, Rules, Scope, Target, TargetKind,
    };
    use serde_json::json;
    use std::path::PathBuf;

    #[test]
    fn a_listed_program_is_asked_as_host() {
        let workdir = temp_workdir();
        let rules = Rules::new(vec![]);

        let check = check(
            &rules,
            &Place {
                workdir: &workdir,
                home: None,
                session_start: None,
            },
            &Protection::default(),
            "run_command",
            &json!({"command": "gh pr list"}),
            &Vec::new,
        );
        assert!(check.host.is_some());
        assert_eq!(check.decision, Decision::Ask(None));
        assert_eq!(check.proposal.unwrap().kind, TargetKind::Host);

        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn a_host_grant_does_not_cover_another_directory_or_a_once_only_call() {
        let workdir = temp_workdir();
        std::fs::create_dir_all(workdir.join("sub")).unwrap();
        std::fs::write(workdir.join("deploy.sh"), "echo hi").unwrap();
        let grant = |pattern: &str| Rule {
            id: 1,
            scope: Scope::Global,
            target: Target::parse(TargetKind::Host, pattern, None).unwrap(),
            action: Action::Allow,
            note: None,
            origin: Origin::Human,
        };
        let rules = Rules::new(vec![grant("git push"), grant("bash deploy.sh")]);
        let place = Place {
            workdir: &workdir,
            home: None,
            session_start: None,
        };
        let decide = |args: serde_json::Value| {
            check(
                &rules,
                &place,
                &Protection::default(),
                "run_command",
                &args,
                &Vec::new,
            )
        };

        for args in [
            json!({"command": "git push", "host": true, "cwd": "sub"}),
            json!({"command": "git push", "host": true, "cwd": "../elsewhere"}),
            json!({"command": "bash deploy.sh", "host": true}),
        ] {
            let checked = decide(args.clone());
            assert_eq!(checked.decision, Decision::Ask(None), "{args}");
            assert!(checked.host.unwrap().once_only, "{args}");
        }

        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn an_irreversible_act_asks_each_time_even_with_a_grant() {
        let workdir = temp_workdir();
        let grant = |pattern: &str| Rule {
            id: 1,
            scope: Scope::Global,
            target: Target::parse(TargetKind::Host, pattern, None).unwrap(),
            action: Action::Allow,
            note: None,
            origin: Origin::Human,
        };
        let rules = Rules::new(vec![
            grant("terraform apply tfplan"),
            grant("ssh nas uptime"),
        ]);
        let place = Place {
            workdir: &workdir,
            home: None,
            session_start: None,
        };

        let act = check(
            &rules,
            &place,
            &Protection::default(),
            "run_command",
            &json!({"command": "terraform apply tfplan"}),
            &Vec::new,
        );
        assert_eq!(act.decision, Decision::Ask(None));
        let host = act.host.unwrap();
        assert!(host.once_only);
        assert_eq!(host.irreversible.as_deref(), Some("terraform apply"));

        let plain = check(
            &rules,
            &place,
            &Protection::default(),
            "run_command",
            &json!({"command": "ssh nas uptime"}),
            &Vec::new,
        );
        assert_eq!(plain.host.unwrap().irreversible, None);

        let _ = std::fs::remove_dir_all(&workdir);
    }

    fn temp_workdir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fennec-rules-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn command_rule(id: i64, pattern: &str, action: Action) -> Rule {
        Rule {
            id,
            scope: Scope::Global,
            target: Target::parse(TargetKind::Command, pattern, None).unwrap(),
            action,
            note: None,
            origin: Origin::Human,
        }
    }

    fn tool_rule(id: i64, pattern: &str, action: Action) -> Rule {
        Rule {
            id,
            scope: Scope::Global,
            target: Target::parse(TargetKind::Tool, pattern, None).unwrap(),
            action,
            note: None,
            origin: Origin::Human,
        }
    }

    fn path_rule(id: i64, pattern: &str, access: Access, action: Action) -> Rule {
        Rule {
            id,
            scope: Scope::Global,
            target: Target::parse(TargetKind::Path, pattern, Some(access)).unwrap(),
            action,
            note: None,
            origin: Origin::Human,
        }
    }

    #[test]
    fn a_block_command_rule_refuses_the_whole_command() {
        let workdir = temp_workdir();
        let rules = Rules::new(vec![command_rule(1, "rm -rf", Action::Block)]);

        let refused = check(
            &rules,
            &Place {
                workdir: &workdir,
                home: None,
                session_start: None,
            },
            &Protection::default(),
            "run_command",
            &json!({"command": "cd x && rm -fr y"}),
            &Vec::new,
        );
        assert!(matches!(
            refused.decision,
            Decision::Block(rule) if rule.id == 1
        ));
        assert_eq!(refused.subject, "cd x && rm -fr y");

        let allowed = check(
            &rules,
            &Place {
                workdir: &workdir,
                home: None,
                session_start: None,
            },
            &Protection::default(),
            "run_command",
            &json!({"command": "ls"}),
            &Vec::new,
        );
        assert_eq!(allowed.decision, Decision::Allow(None));

        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn a_block_tool_rule_refuses_the_tool_name() {
        let workdir = temp_workdir();
        let rules = Rules::new(vec![tool_rule(1, "web_search", Action::Block)]);

        let refused = check(
            &rules,
            &Place {
                workdir: &workdir,
                home: None,
                session_start: None,
            },
            &Protection::default(),
            "web_search",
            &json!({}),
            &Vec::new,
        );
        assert!(matches!(
            refused.decision,
            Decision::Block(rule) if rule.id == 1
        ));
        assert_eq!(refused.subject, "web_search");

        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn a_block_path_rule_refuses_matching_write_paths() {
        let workdir = temp_workdir();
        let rules = Rules::new(vec![path_rule(1, "secrets/", Access::Write, Action::Block)]);

        let relative = check(
            &rules,
            &Place {
                workdir: &workdir,
                home: None,
                session_start: None,
            },
            &Protection::default(),
            "write_file",
            &json!({"path": "secrets/a.txt"}),
            &Vec::new,
        );
        assert!(matches!(
            relative.decision,
            Decision::Block(rule) if rule.id == 1
        ));
        assert_eq!(relative.subject, "secrets/a.txt");

        let absolute = check(
            &rules,
            &Place {
                workdir: &workdir,
                home: None,
                session_start: None,
            },
            &Protection::default(),
            "write_file",
            &json!({"path": workdir.join("secrets/a.txt").to_string_lossy()}),
            &Vec::new,
        );
        assert!(matches!(
            absolute.decision,
            Decision::Block(rule) if rule.id == 1
        ));
        assert_eq!(absolute.subject, "secrets/a.txt");

        let other = check(
            &rules,
            &Place {
                workdir: &workdir,
                home: None,
                session_start: None,
            },
            &Protection::default(),
            "write_file",
            &json!({"path": "src/a.rs"}),
            &Vec::new,
        );
        assert_eq!(other.decision, Decision::Allow(None));

        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn a_read_outside_the_workdir_asks_by_default() {
        let workdir = temp_workdir();
        let outside = std::env::temp_dir().join(format!("fennec-rules-outside-{}", new_id()));
        std::fs::write(&outside, "outside").unwrap();
        let rules = Rules::default();

        let check = check(
            &rules,
            &Place {
                workdir: &workdir,
                home: None,
                session_start: None,
            },
            &Protection::default(),
            "read_file",
            &json!({"path": outside.to_string_lossy()}),
            &Vec::new,
        );
        assert_eq!(check.decision, Decision::Ask(None));
        assert_eq!(
            check.proposal,
            Some(Proposal {
                kind: TargetKind::Path,
                // the file's directory: "this path and its subdirectories"
                pattern: format!("{}/", outside.parent().unwrap().to_string_lossy()),
                access: Some(Access::Read),
            })
        );

        let _ = std::fs::remove_file(&outside);
        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn a_read_in_an_own_root_needs_no_approval() {
        let workdir = temp_workdir();
        let root = std::env::temp_dir().join(format!("fennec-rules-own-{}", new_id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("page.html");
        std::fs::write(&file, "page").unwrap();
        let rules = Rules::default();

        let check = check(
            &rules,
            &Place {
                workdir: &workdir,
                home: None,
                session_start: None,
            },
            &Protection::default(),
            "read_file",
            &json!({"path": file.to_string_lossy()}),
            &|| vec![root.clone()],
        );
        assert_eq!(check.decision, Decision::Allow(None));

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn a_traversal_out_of_an_own_root_still_asks() {
        let workdir = temp_workdir();
        let root = std::env::temp_dir().join(format!("fennec-rules-own-{}", new_id()));
        std::fs::create_dir_all(&root).unwrap();
        let outside = std::env::temp_dir().join(format!("fennec-rules-outside-{}", new_id()));
        std::fs::write(&outside, "outside").unwrap();
        let rules = Rules::default();

        let check = check(
            &rules,
            &Place {
                workdir: &workdir,
                home: None,
                session_start: None,
            },
            &Protection::default(),
            "read_file",
            &json!({
                "path": root
                    .join("..")
                    .join(outside.file_name().unwrap())
                    .to_string_lossy()
            }),
            &|| vec![root.clone()],
        );
        assert_eq!(check.decision, Decision::Ask(None));

        let _ = std::fs::remove_file(&outside);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn an_allow_path_rule_grants_a_home_path_read() {
        let workdir = temp_workdir();
        let home = std::env::temp_dir().join(format!("fennec-rules-home-{}", new_id()));
        std::fs::create_dir_all(home.join(".ssh")).unwrap();
        std::fs::write(home.join(".ssh").join("config"), "host example").unwrap();
        let rules = Rules::new(vec![path_rule(1, "~/.ssh/", Access::Read, Action::Allow)]);

        let check = check(
            &rules,
            &Place {
                workdir: &workdir,
                home: Some(home.to_string_lossy().as_ref()),
                session_start: None,
            },
            &Protection::default(),
            "read_file",
            &json!({"path": home.join(".ssh").join("config").to_string_lossy()}),
            &Vec::new,
        );
        assert!(matches!(
            check.decision,
            Decision::Allow(Some(rule)) if rule.id == 1
        ));

        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&workdir);
    }

    #[test]
    fn a_waiver_overrides_the_matching_path_rule() {
        let workdir = temp_workdir();
        let rules = Rules::new(vec![path_rule(1, "todo/", Access::Write, Action::Block)]);
        let protection = Protection::default().exempting(&["todo/cli.py".to_string()]);

        let waived = check(
            &rules,
            &Place {
                workdir: &workdir,
                home: None,
                session_start: None,
            },
            &protection,
            "write_file",
            &json!({"path": "todo/cli.py"}),
            &Vec::new,
        );
        assert_eq!(waived.decision, Decision::Allow(None));

        let other = check(
            &rules,
            &Place {
                workdir: &workdir,
                home: None,
                session_start: None,
            },
            &protection,
            "write_file",
            &json!({"path": "todo/other.py"}),
            &Vec::new,
        );
        assert!(matches!(
            other.decision,
            Decision::Block(rule) if rule.id == 1
        ));

        let _ = std::fs::remove_dir_all(&workdir);
    }
}
