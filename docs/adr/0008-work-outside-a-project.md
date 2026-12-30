---
status: "superseded by 0010"
date: "2026-12-10"
---

# Work outside a project: host commands on approval, an undo for edits made in place

## Context and problem statement

fennec is built for framed work on a git project: worktrees, a review gate, integration. A second
use keeps coming up, from the maintainer and from people trained on AI tools: a plain assistant
that edits files in any folder and runs everyday commands (`ssh`, `kubectl`, `gh`, `git commit`)
without a plan, a worktree or a repository.

Two things block it today:

- every model command runs in the bwrap sandbox, with no network by default, `.git` read-only and
  secrets hidden, and nothing lets one command out except turning the sandbox off for everything
  in Settings;
- a session that edits in place has no safety net of its own: in a folder without git nothing
  undoes the agent's edits, and in a repository they mix with the human's uncommitted work.

A simple session already opens in place, git or not (`web.rs`, `place`); only workflows open a
worktree, and only in a repository. The chat works in a scratch folder without git (`chat.rs`).
So the session model does not change; what is missing is the way out of the sandbox and the undo.

## Decision

### 1. A command leaves the sandbox only on the human's approval

- `run_command` gains two optional fields: `host: true` and `reason` (required when `host` is
  set). Without `host`, nothing changes: the command runs in the sandbox, with no click.
- The kernel also treats a call as a host call, whatever the model said, when one of its parsed
  segments (the existing `segments()`: through `env`, `sudo`, `timeout`, `xargs`, `sh -c`) starts
  with a program that only works on the host: `ssh`, `scp`, `rsync`, `kubectl`, `gh`, `git push`,
  `git commit`. A missed flag thus costs no failed round trip, and sessions started before this
  change, whose tool definitions are frozen (non-negotiable rule 7), still reach the host through
  the same approval. The list only adds asks: a program missing from it runs in the sandbox and
  fails there, harmlessly.
- A host call is always an "ask", whatever the rules say, except a matching host grant (below).
  The turn pauses on the existing approval card (`rule.approval_requested`), which shows the
  command, the reason, and that it will run outside the sandbox. The human answers once (the
  default, on Enter), for the session, always, or never.
- fennec runs the recorded call itself, outside bwrap, in the session's workdir, with the human's
  environment. The model never retries.
- Grants and rules for host calls use a new rule target kind, `host`, matched like `command`
  (exact command). An `allow` on a `command` never authorizes a host call. A `block` on a
  `command` still refuses the same command asked as a host call: a blocked command is blocked
  everywhere.
- **No standing grant on a file the model can rewrite.** A host call one of whose arguments
  resolves to a file inside the session's workdir (`bash x.sh`, `kubectl apply -f x.yaml`,
  `make`, `just deploy` reading the workdir's `Makefile`/`Justfile`) can only be answered once or
  never: the model may rewrite that file in the sandbox between two calls, so a session or always
  grant would run new model output on the host without the human reading it.
- **A host command is never taken for the human.** The server already refuses a local connection
  opened by a process inside a bwrap fennec started (`sandbox/peer.rs`). It refuses, the same way,
  a connection opened by any process descending from a host command fennec started: such a
  command cannot answer an approval, add a rule or enable a plugin through fennec's API. On
  Linux the server walks the connecting process's ancestry in `/proc`; on macOS a host command
  runs under a Seatbelt profile that allows everything except fennec's own port.
- With the human away (night mode, queued runs), a host call is refused, like any "ask".
- The tool card marks the call as run outside the sandbox and approved by the human (verified).

Git has no special place here: in a folder that is a repository, `git commit` is a host command
like any other. In a project session `.git` stays read-only in the sandbox; worktrees and
integration are unchanged.

### 2. Edits made in place get an undo

- Before `write_file` or `edit_file` changes a file in a session that works in place (no
  worktree: the chat, a folder without git, or a repository opened in place), fennec copies the
  original (or records that it did not exist) into its store, under the session. The tool card
  gets an undo button; undo restores the file (or deletes the one the tool created) and records it.
- Undo restores the file as it was before the tool's edit: changes made to it afterwards, by a
  later tool call or a shell command, are lost too. The undo button says so.
- A file over the snapshot cap (10 MiB) is written without a copy; its card says it cannot be
  undone.
- Files changed only by a shell command are not covered; the user docs say so.
- A session's copies are deleted with the session.
- In a session without git, the git-only features (integration, review gate, risk map, branch,
  unintegrated work) are absent rather than failing.

## Considered options

- **Retry outside the sandbox when a sandboxed command fails** (network refused, read-only file).
  Rejected: failures are too varied to detect reliably, and a retry hides from the human that the
  command needed the host.
- **A network-only escalation, separate from the host.** Rejected: for a command the human read,
  the gain is small, and `ssh`, `kubectl` and `gh` need the human's credentials anyway.
- **A credentials broker inside the sandbox.** Rejected: fennec cannot mint scoped kube or ssh
  credentials, and filtering verbs is token matching again.
- **A relaxed "assistant mode"**, the sandbox off for one session. Deferred: it goes against the
  per-command approval decided for this change. To be reconsidered from real use: the number of
  approval cards per hour.
- **A grant per read verb** (`kubectl get`, `gh pr view`) for the `host` kind. Deferred to a
  prototype: replay a real transcript and count the cards first; it gives `host` a matching
  different from `command`.
- **Undo through a shadow git repository in the store** (work tree = the folder): it would also
  cover shell edits. Deferred to a prototype: measured at 0.8 s for a first snapshot of 5,000
  files (large files excluded) and 10 ms for the next, but untested on a large folder such as `~`.
- **Undo through a git repository inside the folder.** Rejected: it writes into the human's folder
  and would be mistaken for theirs.
- **A separate product for non-code work.** Rejected for now: the approval, rules and sandbox
  machinery already lives in fennec.

## Consequences

- Rule 2 holds: the kernel never runs model output on its own; a host command runs only after the
  human read it and said yes, and a standing grant never covers a file the model can rewrite.
- A host command sees what the human's shell sees: `~/.ssh`, tokens, the network, fennec's store,
  and a repository's hooks. That is the risk the human accepts at each approval. `SECURITY.md`
  says so, that a session grant widens it to every identical command, and that host programs not
  on the list rely on the model asking.
- New wire: the `host` rule target kind, the snapshot and undo events, and `#[serde(default)]`
  fields on existing events. No existing name changes (ADR 0005).

## Verification

- No host call runs without an approval or a matching host grant; a `command` allow never
  authorizes one; a `command` block refuses one; night mode refuses one (agent tool-call tests).
- A listed program is asked as a host call without the flag, including through `sudo` and
  `sh -c` (test).
- A host call naming a file of the workdir offers no session or always answer (test).
- A connection from a process descending from a host command is refused by the server (end to end
  test next to the existing sandboxed-client one in `sandbox/peer.rs`).
- A sandboxed call is unchanged and still asks nothing (test).
- Undo restores a modified file, deletes a created one, and refuses when no copy exists (tests).
