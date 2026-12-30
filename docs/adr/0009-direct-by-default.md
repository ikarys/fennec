---
status: "superseded by 0010"
date: "2026-12-20"
---

# A session starts direct; an irreversible act on a shared system asks every time

## Context and problem statement

fennec was built around framed work on code: a new session opened on the Plan agent inside the
**Plan, build, verify** workflow, with its plan approval, tests gate, verification, review gate and
integration. That frame is right for a change worth framing. Most of an engineer's day is not
that: reading a log, debugging, analysing an incident, fixing a configuration, changing
infrastructure, writing a page of documentation. For that work every action paid for the layers,
and it went to other tools.

ADR 0008 made the unframed session possible (host commands on approval, an undo for edits made
in place). Two things remained:

- the default: a new session still started as Plan with its workflow, and no embedded agent was
  written for work that is not a code change;
- the guard: a session without a worktree and without the integration gate has one gate left,
  the host approval, and a standing answer (session, always) turns it into a formality. For
  `terraform apply` or `kubectl delete` the same line run later acts on a different state, and
  nothing in fennec undoes it.

How does fennec get out of the way for everyday work without leaving shared systems to a
standing grant?

## Decision

### 1. A new session starts as the Direct agent

- A new embedded agent, `direct` (`agents/direct.agent.md`): it works in the human's folder,
  read-write, on whatever is asked, with no plan and no report format. Its prompt covers
  proportion, investigating before concluding, evidence, commands, shared systems and edits.
- `POST /api/sessions` without a `mode` records `direct` in the log (`mode.changed`). The agent
  list is served with `direct` first and the UI takes the first agent for a draft session.
- A log that names no agent keeps resolving to `plan`: sessions stored before this change, CLI
  runs (`fennec run`) and child sessions keep their agent. A stored session never changes agent
  on its own, and its prompt prefix stays byte for byte (non-negotiable rule 7).
- Workflows are unchanged and start only when the human picks one: **Plan** and **Build** stay
  in the composer's menu, one click away.

### 2. An irreversible act on a shared system asks every time

- A closed table (`domain/irreversible.rs`) names, per tool, the subcommands that change a shared
  system in a way nothing in fennec undoes: `terraform`, `tofu` and `terragrunt` (`apply`,
  `destroy`, `import`, `taint`, `state rm`…), `kubectl` (`apply`, `delete`, `patch`, `scale`,
  `rollout restart`…), `helm` (`install`, `upgrade`, `uninstall`, `rollback`…), `flux`
  (`reconcile`, `suspend`…) and `argocd` (`sync`, `delete`, `rollback`…).
- Such a command is a host call whatever the model flagged. Its approval offers once or never:
  no session answer, no always rule, and an existing `host` allow rule does not cover it. The
  card names the act (`irreversible`, an optional field on `rule.approval_requested`).
- Classification fails closed. The tool is looked for anywhere in a parsed segment, so a wrapper
  or a shell keyword the splitter leaves in place (`then`, `do`, `!`, `eval`, `watch`) hides
  nothing, and any later word that is one of the tool's acting verbs makes the command the act.
  A leading read subcommand (`kubectl get`, `terraform plan`, `helm list`) clears it. A flag
  never does: `kubectl apply --dry-run=client` still asks.
- With the human away the act is refused, as any host call is.
- The Direct agent's prompt asks it to read the current state first, to name the target and
  what cannot be undone in the reason, to call the act alone, and to apply a saved plan rather
  than an auto-approve flag. That is guidance to a model (indicative); the kernel's ask is the
  guarantee.

## Considered options

- **Keep Plan as the default and add Direct as one more choice.** Rejected: the friction is the
  default itself, and a choice the human must make before every small task is the layer again.
- **Change what a log naming no agent resolves to** (`plan` → `direct`). Rejected: every stored
  session, CLI run and child session would change agent silently, and a running session's prompt
  would be rewritten.
- **Widen the Builder agent instead of adding one.** Rejected: its method and report format are
  what the workflows rely on; one prompt for both jobs would serve neither.
- **Leave irreversible commands to the human's own rules** (a `block` or an Ask rule per
  command). Rejected: a guard that is off until configured, and rules match an exact command,
  not a verb.
- **Read flags to clear the safe variants** (`--dry-run`, a saved plan file). Rejected: flag
  semantics differ per tool and version, and a wrong clear is worse than one more card.
- **Show the target on the card** (kube context and namespace, terraform workspace and backend),
  computed by fennec. Deferred to its own ADR: it means reading the kubeconfig with `KUBECONFIG`'s
  merge rules and the backend configuration, and deciding what of it enters the log and the
  model's view. A wrong target marked verified is worse than none.
- **A standing grant per read verb** (`kubectl get`, `gh pr view`). Still deferred (ADR 0008):
  in the end-to-end check below, two read cards came before the act.

## Consequences

- Everyday work costs no plan, no worktree and no gate: the human types, the agent acts in the
  folder, and a workflow is a decision, not a toll.
- A direct session has no integration gate: its edits land in the human's folder, with the undo
  of ADR 0008 per edit and git for the rest. The model still cannot commit on its own (`.git` is
  read-only in the sandbox, `git commit` is a host call).
- The table is a guard-rail on the honest path, not containment. A tool it does not name (a
  cloud CLI, `pulumi`, `ansible`, a SQL client), a script or alias that wraps one, or an API
  called with `curl` is not recognised; `SECURITY.md` lists this. Containment stays the sandbox
  (no network, credentials hidden) and the host approval every such command already needs.
- Each read on a host tool still costs a card until read-verb grants exist.
- Follow-up: the sandbox's hidden paths do not yet cover every infrastructure tool's
  credentials; the list should be reviewed against the tools of the table.
- `fennec run` still starts as `plan`; whether the CLI follows the UI is left open.
- New wire: one optional, additive field (`irreversible`). No existing name changes (ADR 0005).

## Verification

- A session created without an agent records `direct`, one created as `plan` records nothing,
  an unknown agent is refused with 400 (route tests); `direct` is listed first and is a
  top-level, read-write embedded agent (tests).
- The table: acts named by program and verb; wrappers, lists, keywords and paths; read commands;
  doubtful commands taken as the act (tests in `domain/irreversible.rs`).
- An irreversible act is a host call, asks even with a matching `host` grant, and its approval
  names the act and takes one answer (tests); the field on the wire and the card in the UI
  (tests).
- End to end with a local model, 2026-12-20: a Direct session fixed a script in place in four
  tool calls, with no worktree and no branch; `kubectl -n staging delete pod web-0` (against a
  stub) produced a card marked irreversible offering once and never only, and the `kubectl get`
  that followed offered the standing answers again.
