---
status: proposed
date: "2026-12-10"
---

# Work outside a project: host commands on approval, folders without git

## Context and problem statement

fennec is built for framed work on a git project: worktrees, a review gate, integration. A second
use keeps coming up, from the maintainer and from people trained on AI tools: a plain assistant
that edits files in any folder and runs everyday commands (`ssh`, `kubectl`, `gh`, `git commit`)
without a plan, a worktree or a repository.

Two things block it today:

- every model command runs in the bwrap sandbox, with no network by default, `.git` read-only and
  secrets hidden, and nothing lets one command out;
- a folder without git has no safety net: in a project, git is what lets the human undo the
  agent's edits.

The chat already works in a scratch folder without git (`chat.rs`), so the second point is about
the safety net and the folders other than the scratch, not about the session model.

## Decision

### 1. A command leaves the sandbox only on the human's approval

- `run_command` gains two optional fields: `host: true` and `reason` (required when `host` is
  set). Without `host`, nothing changes: the command runs in the sandbox, with no click.
- A `host` call is always an "ask", whatever the rules say, except an existing grant for it (below).
  The turn pauses on the existing approval card (`rule.approval_requested`), which shows the
  command, the reason, and that it will run outside the sandbox. The human answers once, for the
  session, always, or never.
- fennec runs the recorded call itself, outside bwrap, in the session's workdir, with the human's
  environment. The model never retries.
- Grants and rules for host calls use a new rule target kind, `host`, matched on the parsed
  command tokens like `command`. An `allow` on a `command` never authorizes a host call. A
  `block` on a `command` still refuses the same command asked with `host`: a blocked command is
  blocked everywhere.
- With the human away (night mode, queued runs), a host call is refused, like any "ask".
- The tool card marks the call as run outside the sandbox and approved by the human (verified).
- The tool definitions are frozen per session (non-negotiable rule 7): sessions started before
  the change keep the old definition and never see `host`.

Git has no special place here: in a folder that is a repository, `git commit` is a host command
like any other. In a project session, `.git` stays read-only in the sandbox, so a model commit
still needs this approval; worktrees and integration are unchanged.

### 2. A session in a folder without git gets an undo instead

- A session whose workdir is not a git repository (the chat's scratch, or a project folder without
  `.git`) opens in place: no worktree, and the git-only features (integration, review gate, risk
  map, branch, unintegrated work) are absent rather than failing.
- Before `write_file` or `edit_file` changes a file in such a session, fennec copies the original
  (or records that it did not exist) into its store, under the session. The tool card gets an
  undo button; undo restores the file (or deletes the one the tool created) and records it.
- A file over the snapshot cap (10 MiB) is written without a copy; its card says it cannot be
  undone.
- Files changed by a shell command are not covered: the card of a command says nothing about
  undo. This is stated in the user docs.
- A session's copies are deleted with the session.

## Considered options

- **Retry outside the sandbox when a sandboxed command fails** (network refused, read-only file).
  Rejected: failures are too varied to detect reliably, and a retry hides from the human that the
  command needed the host.
- **A relaxed "assistant mode"** with the host and network open for a whole session. Deferred:
  it weakens non-negotiable rule 2 and fennec's message. To be reconsidered from real use of
  per-command approval.
- **A separate product for non-code work.** Rejected for now: the approval, rules and sandbox
  machinery already lives in fennec.
- **Undo through a hidden git repository in the folder.** Rejected: it writes into the human's
  folder and would be mistaken for theirs.

## Consequences

- Rule 2 holds: the kernel never runs model output on its own; a host command runs only after the
  human read it and said yes.
- A host command sees what the human's shell sees: `~/.ssh`, tokens, the network, fennec's store,
  and a repository's hooks. That is the risk the human accepts at each approval; `SECURITY.md`
  says so, and that a session grant widens it to every matching command.
- New wire: the `host` rule target kind, the snapshot and undo events, and `#[serde(default)]`
  fields on existing events. No existing name changes (ADR 0005).

## Verification

- No host call runs without an approval or a matching grant; a `command` allow never authorizes
  one; a `command` block refuses one; night mode refuses one (tests in the agent's tool-call
  tests).
- A sandboxed call is unchanged and still asks nothing (test).
- Undo restores a modified file, deletes a created one, and refuses when no copy exists (tests).
- A session in a folder without git opens with no worktree and its project lists without git
  fields (tests).
