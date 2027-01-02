# AGENTS.md: Fennec

How to work in this repository. What Fennec is and how it is used: `README.md`. Its API: `CONTRACT.md`.

## Thesis

Hand real work to a local agent, leave, and come back to something worth keeping. It works on a copy, proves what it
did, and nothing reaches the files or the repository of the user before they say so. Every change serves that.

## Where things are

- `core`: the rules, without any input or output. What the page shows is computed in its `view/`.
- `engine`: the agent engine (loop, tools, session, compaction), run in the sandbox as `fennec engine`.
- `server`: sandbox, models, copies, git, previews, figures, HTTP. Its tests run with a fake engine.
- `web`: the page, in React.
- `docs/adr/`: decisions. `docs/devs/releasing.md`: branches, versions, binaries. `SECURITY.md`: what is protected.
- The data of a running Fennec is in `~/.local/share/new-fennec`: never write there from a test.

## Rules that do not move

1. **What reaches the user's folder is the user's decision.** The agent works on a copy. Files, commits and commands on
   the machine wait for a yes, given once or for a scope the user named.
2. **What a model writes is not trusted.** It runs in the sandbox, and never outside of it before the user read it:
   that includes the hooks of a repository.
3. **The server only answers local pages** that have the key. Never relax the checks of `server/src/http/guard.rs`.
4. **The prompt only grows.** A model server reuses its work only for an exact prefix: never rewrite what was sent,
   except to sum up, on purpose.
5. **No intelligence in the page.** Decisions, computed states and words come from the server.
6. **Fennec stays light.** Measure a change that could cost CPU, memory or GPU: the Machine screen has the figures.

## Code

- Everything is in Rust. Only the page is in JavaScript, and `server/assets/look.js`, which drives a browser.
- Files are organised by domain of responsibility. No god file, no catch-all module.
- Clean Code, Clean Architecture, KISS and SOLID. Reuse what exists before writing more.
- Docstrings on types and methods. Other comments only when they are useful.
- In the page everything is a reusable component, and files are split by domain, as on the server.
- Test what we write, not external libraries. Deleting, skipping or weakening a test needs its reason in the commit.
- Every input is hostile: arguments, files, network, output of a model. A change that reads one says what it guards
  against, and has its test.
- No new dependency without its reason in the commit. No TODO, placeholder or dead code. No secret anywhere.

## Commands

- `just dev` runs it. `just check` must pass before a commit: page, lints, `just test`, `just test-web`, licences.
  `just --list` shows the rest.
- `just setup` once per clone: the git hooks.

## Commits and branches

- Conventional Commits, imperative, in English. Commits with AI-written content end with one
  `Assisted-by: <Tool>:<model>` trailer per model, never `Co-Authored-By` for a model.
- Branches go to `develop` by pull request. Versions are never edited by hand.
- Never without a human: merge to `main`, release, delete data.

Licence AGPL-3.0-only, contributions under the same licence (`CONTRIBUTING.md`). This project follows the Vibecoding
Convention at level 2 (`VIBECODING.md`).
