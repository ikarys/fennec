<p align="center">
  <img src="docs/images/brand/emblem.png" width="180" alt="fennec">
</p>

<h1 align="center">fennec</h1>

<p align="center">
  <strong>AI-assisted development that keeps you the author of your software.</strong>
</p>

<p align="center">
  <em>AI-written code is abundant. Understanding, mastery and responsibility are rare.<br>fennec tools what is rare.</em>
</p>

<p align="center">
  <a href="https://ikarys.github.io/fennec/">Website</a> &nbsp;·&nbsp; Linux, macOS &nbsp;·&nbsp; one Rust binary &nbsp;·&nbsp; local models first &nbsp;·&nbsp; AGPL-3.0
</p>

<p align="center">
  <a href="VIBECODING.md"><img src="https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/ikarys/fennec/main/audit/status.json" alt="Vibecoding Convention"></a>
</p>

---

Most coding agents optimise for writing code fast. fennec is for professional developers who work with AI and want to stay the authors of their software: you frame the work, the agent loop runs the steps, then waits for your review. Nothing is integrated without a human decision.

Status: early. Linux and macOS; on Windows, through WSL2.

AI assistance: fennec is largely written with AI models, openly. What was used, how every change is reviewed and how to re-run the checks: [VIBECODING.md](VIBECODING.md) and [VERIFICATION.md](VERIFICATION.md).

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/ikarys/fennec/main/install.sh | sh
```

The script installs the latest release (`x86_64`/`aarch64` Linux, Apple Silicon/Intel macOS) into `~/.local/bin` after
checking its checksum; `FENNEC_VERSION` picks a tag, `FENNEC_INSTALL_DIR` the directory. With
[mise](https://mise.jdx.dev): `mise use -g github:ikarys/fennec`. Or download a tarball from the
[releases](../../releases) by hand.

Linux requirements: glibc 2.35 or later (Ubuntu 22.04, Debian 12 and newer) and `bwrap` (package `bubblewrap`) for the command sandbox. On Ubuntu 23.10 and later, AppArmor forbids the user namespaces bwrap needs; the Settings page says so and [docs/devs/releasing.md](docs/devs/releasing.md#installing-a-binary) gives the fix.

### From source

Needs Rust (stable), Node.js and [just](https://github.com/casey/just).

```bash
just            # build the UI, then run the release server on http://127.0.0.1:7777
just check      # the contributor gate: formatting, clippy, tests, UI build
```

### Run as a service, update

`install.sh` also writes a systemd user service (`~/.config/systemd/user/fennec.service`, never overwritten
once there) and starts it; `FENNEC_SERVICE=none` skips that. Without a systemd user session, run `fennec serve`
yourself. Put the model variables of "Configuration" in the unit as `Environment=` lines if you use them.

Installed another way (mise, by hand)? `fennec service install` sets the service up, on Linux and macOS, and
`fennec service start|stop|restart` controls it.

```bash
journalctl --user -u fennec -f         # its logs
sudo loginctl enable-linger "$USER"    # start at boot, before any login
fennec update --check                  # is a newer release out?
fennec update                          # install it (the service restarts on it)
```

On macOS, `install.sh` writes a launchd user agent (`~/Library/LaunchAgents/dev.fennec.plist`, never overwritten, with the PATH of the shell that ran the installer) and starts it; `FENNEC_SERVICE=none` skips it. Logs go to `~/Library/Logs/fennec.log`; `launchctl kickstart -k gui/$(id -u)/dev.fennec` restarts it.

The top bar shows an arrow when a newer release is out; a click installs it and the server restarts on it
(refused while a turn runs). Under WSL, systemd must be on (`[boot]` `systemd=true` in `/etc/wsl.conf`).

## Quick start

```bash
fennec doctor                   # what is missing: model, sandbox, git, a project, scanners
fennec                          # web UI on http://127.0.0.1:7777
cd ~/code/my-project && fennec run "add a --verbose flag"   # or the CLI
```

Point fennec at a model with `FENNEC_LLM_URL` (or add providers on the Settings page), open a
project folder from the home page, describe the change and approve the plan.

Port 7777 taken? `fennec --port 7788`, or set it for good in `~/.config/fennec/settings.yaml` (`port: 7788`),
also editable on Settings > Security > Network.

### Remote access

fennec listens on 127.0.0.1 only, and needs no password there. To use it from another machine
(fennec on a NAS, say), set a password and allow remote connections on Settings > Security > Network,
then restart from there. Or, from a shell:

```bash
fennec remote enable      # asks for a password if none is set, then listens on 0.0.0.0
fennec service restart    # or start fennec again; `fennec remote disable` goes back to 127.0.0.1
```

A remote browser gets a login page, then a session cookie (30 days, lost when fennec restarts).
Local use stays password-free. fennec speaks plain HTTP: across an untrusted network, put it behind
TLS, for example Tailscale, an SSH tunnel (`ssh -L 7777:127.0.0.1:7777 nas`, no password needed) or a
reverse proxy. A reverse proxy must pass the original `Host` (Caddy does by default; nginx needs
`proxy_set_header Host $host;`):

```
fennec.example.lan {
    reverse_proxy 127.0.0.1:7777
}
```

The play button's servers and the preview still bind 127.0.0.1: open them through an SSH tunnel.

## Why fennec rather than Claude Code or Codex?

Claude Code and Codex optimise how fast an agent writes code. fennec optimises you staying the author of that code: a different job, not a better one.

- **No commit reaches your branch without you.** The model cannot commit: `.git` is read-only in its sandbox. Workflows and tasks run in their own `fennec/` worktree, and only your "Integrate" click, after the review gate, cherry-picks the work. In other tools the agent works in your checkout and permissions decide, and they can be switched off. A Direct session edits your files in place, but still cannot commit on its own.
- **Checked, not trusted.** The approved plan's "Done when" criteria run as commands fennec executes itself, and fresh agents that did not write the code verify and review it. The review gate flags silenced lints or tests, removed assertions, protected files touched, and architecture rule violations.
- **Provenance is shown.** Everything the UI shows is marked *verified* (computed by fennec) or *indicative* (written by a model).
- **Local-first and frugal.** Any OpenAI-compatible endpoint, a local model included, is a first-class target. The prompt only grows, so the inference cache is reused turn after turn. A usage ledger and per-project monthly budgets keep paid models in check.
- **Tasks and night runs leave a paper trail.** A queue runs your ready tasks unattended at night, within per-task caps on time and tokens. Every decision is recorded with its reason, a morning report follows, and integrating stays your click, one task at a time.
- **Yours.** One Rust binary with an embedded web UI and SQLite, running on your machine, under AGPL-3.0.

**When to pick something else.** With a frontier model, Claude Code and Codex are more mature and more polished agents, with a larger ecosystem. For a quick change you want done now they are more direct; fennec has a Direct mode for that, the one a new session starts on, but its strength is framed, checked work. fennec is early, and runs on Windows only through WSL2.

## How it works

```mermaid
flowchart LR
  A["Task"] --> B["Frame (plan, read-only)"]
  B --> C["Approve plan & criteria"]
  C --> D["Build (worktree, sandbox)"]
  D --> E["Checks & fresh-context review"]
  E --> F["Human review gate"]
  F --> G["Integrate (human click)"]
```

A task is framed in a read-only plan session, then the human approves the plan and its "Done when" criteria. The builder works in a dedicated worktree and sandbox. fennec runs the criterion checks, verifies the result in a fresh context, and presents findings at a review gate. Integration happens only on the human's "Integrate" click.

## Features

### Agent loop & sessions

- Agent loop on the command line and in a web UI with session tabs, a command palette, home, and themes.
- Human pause with `ask_user`; clean stop; open tool calls are closed after a stop or crash.
- Automatic and manual compaction; the new window opens from the model's summary plus facts from the log.
- One choice in the composer: Direct (the default: work in your folder, no plan), Ask (read-only answers), Build (a small change), Plan (plan, build, verify); Expert lists every agent and workflow. A workflow starts only when you pick one.
- Agents (`*.agent.md`) with fixed plan and report formats.
- Skills (`SKILL.md` packages), typed `/compact` and `/<skill>` commands, and a skills panel.
- Vision: images attached to messages, `read_file` returns images, and a context panel shows what the model saw.
- Replay of a typed message; the log stays append-only.
- `!command` in the composer runs a shell command yourself, on your machine and without the model; the composer switches to a visible shell mode, and the output joins the thread for the model's next turn.
- Web search through SearXNG and an embedded browser skill using Playwright.

### Workflows

- Workflow graphs of agent, shell, human, condition, and parallel/join nodes wired by named ports.
- A visual editor; loops are capped per edge; runs can pause on edges or step by step.
- Fresh agents and parallel branches run in child sessions.
- The default workflow runs criteria checks, verifies in a fresh context with `verify` and `review` sub-agents, and sends findings back to the builder.
- A session that runs a workflow works in its own git worktree and branch; your checkout is never written.
- `fennec run --workflow plan-build-verify "<task>"` runs a workflow from the terminal: steps print there and gates read your answer.
- Preview: HTML and Markdown blocks of a message, and the `.html`/`.md` files an agent wrote, rendered in a sandboxed origin.

### Review & integration

- Criteria: the approved plan's "Done when" list is the run's contract; a `criteria` node runs each `check:` command itself, and agent nodes with `verdicts` judge the others.
- Protected files: fennec defaults and project `.agents/protected` are refused to file tools and mounted read-only in the sandbox.
- Integration: one "Integrate" click runs a cherry-pick of a session's worktree branch into the human's repository after a review gate. Git hooks do not run on it (see "Security model").
- The run shows what fennec verified (criteria, protected tests) and writes it into the integration commit.
- Review gate blockers include commits, files, criteria, protected files touched, architecture violations, and bypass detection.
- Bypass detection flags added lines that silence a lint, type check, or test, and tests or assertions removed on balance.
- Architecture guard: `.agents/architecture` rules are checked on lines an integration adds; a violation is a blocker.
- ADRs: MADR files in `docs/adr/` are listed and protected.
- Protected tests: an unchecked "Protect the integrated tests" box in the integration dialog appends integrated test files to `.agents/protected`.

### Tasks & night mode

![The Tasks tab after a night: the board, the queue bar and the night report](site/images/night-report.png)

- The project's **Tasks** board turns an idea into a task with a sheet: objective, context, constraints, out of scope, deliverable and "Done when" criteria; the agent can frame it with you and apply its plan to the sheet.
- **Start the queue** runs the ready tasks one at a time, oldest first, each through the default workflow (plan, build, criteria checks, fresh-context verify and review) in its own session and git worktree.
- Night mode: the queue runs with the human away; the agent answers its own questions and records each decision with its reason, changing the acceptance criteria is refused, and a task that would delete tests, publish, push or handle credentials is halted, not started.
- Per-task caps on duration and tokens (Settings) halt a task; the queue goes on with the next one.
- In the morning: a night report lists each task run with its duration, tokens, criteria passed, decisions taken and files changed, until marked read; integrating stays the human's click, one task at a time.
- The board groups work by stage (to decide, ready, drafts, done) with one next action per task, computed by the server; a cross-project backlog and a counter in the top bar point to what needs the human's eye.

### Project understanding

- Project page shows modules and dependencies read from imports, and writes them to `docs/map.md` on the human's click; the map is marked stale when the code moved.
- ADRs from `docs/adr/` are listed as project documentation.
- Project analysis opens a read-only `analyze` agent session that drafts AGENTS.md philosophy, layers, and rules with file:line sources.

### Settings & models

- Settings page stores per-model parameters, display defaults, and provider settings in SQLite.
- Several providers; the model can be changed per session from the composer.
- The SearXNG instance for web search, the sandbox and its network are set on the Settings page.
- A usage ledger: calls, tokens and speeds per model, kept beyond sessions.
- API keys are sealed at rest with `secret.key` next to the store.

### Budgets and billed models

- A project can have a monthly cost budget, set from a tile in its project page's Health section.
- The month's spend is the usage ledger priced at each model's price (Settings, Providers; per million tokens: input, cached, output).
- At 80 % an alert shows, once exceeded a new turn is refused until the budget is raised or removed.
- Only billed models count: a model on the local provider is not billed by default (its price is an estimate, kept for comparison), a paid provider's model is; the Billed checkbox of each model overrides it. Every price stays displayed either way.

## Platforms

- Linux x86_64 and aarch64: full support; the command sandbox is bubblewrap.
- macOS Apple Silicon and Intel: binaries and launchd service; the command sandbox is Seatbelt (`sandbox-exec`, part of macOS). It hides the same secrets and cuts the same network; commands write their own `TMPDIR`, not `/tmp`, and a protected file's parent directory can be renamed (the review gate still sees the file changed).
- Windows: through WSL2 only, with the same `install.sh`, the browser on Windows opens http://127.0.0.1:7777.

Why not native Windows: fennec's security model rests on the command sandbox: what a model writes runs with the system read-only, the human's secrets (`~/.ssh`, cloud credentials) hidden and no network by default. Linux has bubblewrap and macOS has Seatbelt for that; Windows has no equivalent that an unprivileged program can set up as simply (AppContainer and job objects cover only part of it). Shipping fennec on Windows without that wall would break the promise the review gate relies on; WSL2 gives Windows users the Linux sandbox today. Native Windows can come back if a sound sandbox does.

## Configuration

| Variable | Default | Notes |
| --- | --- | --- |
| `FENNEC_LLM_URL` | none, set in Settings otherwise | OpenAI-compatible endpoint of the `local` provider |
| `FENNEC_MODEL` | first model the endpoint lists | Model of the `local` provider |
| `FENNEC_API_KEY` | none | API key of the `local` provider |
| `FENNEC_MAX_TOKENS` | `32000` | Output token limit of a model call |
| `FENNEC_COMPACT_AT` | `0.85`; `0` disables | Context threshold for automatic compaction |
| `FENNEC_DB` | `~/.local/share/fennec/fennec.db` | SQLite store |
| `FENNEC_USAGE_DB` | `usage.db` next to the store | Usage ledger |

These are defaults: the Settings page adds providers and overrides parameters per model, from the next turn on.

## Security model

- The human owns the CLI/UI and configuration; fennec never blocks them.
- The code that decides, such as integration, never runs what a model wrote.
- The server answers local pages only (`Host`/`Origin` checked, JSON bodies); a remote caller needs the password set with `fennec remote enable` (see "Remote access").
- **Git hooks do not run on fennec's own git commands.** Every git command fennec runs itself (the commit that saves each turn's work in its worktree, the integration's cherry-pick and commit, status and diffs) passes `-c core.hooksPath=/dev/null -c core.fsmonitor=false`: a hook or fsmonitor in a repository may have been written by a model, and fennec's kernel never executes one. Your hooks still run on your own `git commit`; if a check matters (a commit-message format, a linter), run it in your own workflow after integrating, or make it a criterion's `check:` command.
- Git's metadata (`.git`) is read-only inside the command sandbox and refused to the file tools, with no waiver: an agent cannot change the repository's config, hooks or refs through them.
- Model output is untrusted. Commands run in a sandbox (bubblewrap on Linux, Seatbelt on macOS) unless the human turns it off; protected files are refused to file tools and read-only in the sandbox. **What the sandbox blocks, and how to run the app, add a dependency or see the agent's work anyway: [docs/devs/sandbox.md](docs/devs/sandbox.md).**
- The server only answers local pages: `Host` and `Origin` must be `127.0.0.1` or `localhost` and POST bodies must be JSON, so no web page can drive the agent.
- Known gap: the file tools run in fennec's process behind a working-directory guard, and a command can create a new file matching a protected pattern where none existed; the review gate is there to catch it.
- Every claim, the test that proves it, what is not protected and how to report a vulnerability: [SECURITY.md](SECURITY.md).

## Documentation

- [User guide](https://ikarys.github.io/fennec/docs/) (source in [docs/users](docs/users)): install, sessions, plans, the review gate, workflows, the sandbox, settings, CLI
- [docs/devs/sandbox.md](docs/devs/sandbox.md): the command sandbox: what it blocks, how to run, test and see the agent's work
- [SECURITY.md](SECURITY.md): threat model, what is and is not protected, reporting a vulnerability
- [VERIFICATION.md](VERIFICATION.md): how fennec is built and verified, and how to re-run the checks
- [CONTRIBUTING.md](CONTRIBUTING.md): how to contribute, licence of contributions
- [AGENTS.md](AGENTS.md): architecture, conventions
- [docs/devs/api.md](docs/devs/api.md): HTTP API and event format
- [docs/devs/workflows.md](docs/devs/workflows.md): workflow format and run semantics
- [docs/devs/ui.md](docs/devs/ui.md): UI design rules
- [docs/devs/releasing.md](docs/devs/releasing.md): branches, versions, binaries
- [docs/devs/dogfooding.md](docs/devs/dogfooding.md): what fennec building fennec taught us

## How fennec is written

fennec is built with AI, under a human's direction and review: the human frames each change,
reviews it and decides what is merged. The models that wrote code:

- Claude (Anthropic): Opus 5.5, Fable 5.1, Sonnet 5.5;
- Qwen3.8-27B, run locally, both through fennec itself and as an executor Claude delegated to.

Each commit names the models that wrote it in `Assisted-by: <tool>:<model>` trailers, the format
of the Linux kernel, Fedora and LLVM: a model is not an author, so it is never a `Co-Authored-By:`.
Before 2026-10-27, fennec was written with openfox driving the same local Qwen3.8-27B; those commits
carry no trailer, and no log is left to tell them apart one by one.
After that, the record is incomplete before 2026-11-07: Claude's trailers are missing on part of the commits,
and the local Qwen's on most of the work delegated to it. The history was rewritten twice, before
fennec was published. On 2026-11-07, to add the trailers that could be proven: each commit fennec
integrated (`Fennec-Session:`) got the models its session log or usage ledger recorded; twenty
sessions deleted before the ledger existed were credited to Qwen3.8-27B, the only model fennec had
ever been configured with. On 2026-11-08, to turn every `Co-Authored-By:` naming a model into
`Assisted-by:` (code, dates and authors unchanged), and to drop some 600 duplicate commits that two
merges had brought in twice (every branch's code unchanged).
The trust does not rest on who wrote the code but on the checks anyone can re-run: [VERIFICATION.md](VERIFICATION.md).
Contributors follow the same rule (`CONTRIBUTING.md`).

## License

fennec is licensed under [AGPL-3.0-only](LICENSE).

fennec started from [openfox](https://github.com/co-l/openfox), rewritten in Rust; the MIT notice is kept in [THIRD_PARTY.md](THIRD_PARTY.md).
