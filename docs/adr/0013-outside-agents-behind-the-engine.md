---
status: accepted
date: "2027-01-01"
---

# Agents that are programs of their own run behind the engine

## Context and problem statement

Fennec only ran its own engine, on a model it reaches by an API. Many users already pay for a plan that comes with an
agent of its own, such as Claude Code or Codex, and that plan can only be used through that program. How does a session
use one of them, without losing the copy, the review, the commit and the way back, and without Fennec ever handling the
login of the user?

## Considered options

1. Show the program in a terminal beside the session. Fennec would not know what it does: no steps, no review of a turn,
   no workflow.
2. Use its library (SDK) in the place of the program. It wants a key or the login of the user in our hands, and a runtime
   we do not have.
3. Start the unchanged program for each turn, in the sandbox, speak with it in JSON on its input and output, and tell what
   it does in the words of our engine.

## Decision outcome

Option 3. An agent is one more `Engine`: what is above it does not know which one runs.

- **Chosen before the model.** A menu names the agents, and the one of the models only holds those of the agent picked. In
  the settings they have a page apart from the model servers. None is taken without being chosen, and no other model
  answers in its place. The program says which models it has: Fennec keeps no list of them.
- **The login is made by the program**, in a terminal of the page, in a folder of Fennec apart from the one of the user's
  own sessions. Fennec looks at whether the file is there, and never reads, copies nor sends it.
- **Two walls.** The program needs its login, and runs in the same sandbox as what the model asks for. So each command of
  the agent runs in a second sandbox inside the first, where the folder of the login is empty and the program is not seen.
  Claude Code has its commands started by a wrapper of ours, and its own tools that read, search and write files are
  refused that folder. Codex has a sandbox of its own for commands and changes of files: Fennec writes its limits, and
  refuses the turn when Codex does not say that it took them. What the agent leaves behind is never run on the side of the
  login: the program has a home of its own, a `PATH` that is read-only, and a system the agent cannot write in.
- **The folder it works in gives it no orders.** The settings, hooks and servers a repository holds for that program are
  not loaded: they would run with the login at hand. The `AGENTS.md` of the project is given by Fennec, as to our engine.
- **Its sessions stay with the conversation**, in its memory folder: one cannot read another. Going back starts from the
  exact message. After another model, it is told what was said, as our engine is.
- **The tools Fennec lends** (MCP, a command on the machine) go by the same pipe, and no address is opened for them.

### Consequences

- The program is not ours and changes often. What Fennec does not know of it is passed over, and its own words are shown
  when it fails. Tested with Claude Code 2.1.354 and Codex 0.180.0.
- The second wall needs a sandbox inside a sandbox. Where the system refuses it, commands fail, and the login stays hidden.
- What keeps the file tools of Claude Code from the login is a rule of that program, and the inner wall of Codex is made
  by Codex: neither is a wall of Fennec. See `SECURITY.md`.
- Codex takes the lent tools when a session starts, and keeps that list. One lent later starts a new session from what was
  said, which costs the reading of it again. It is the same when going back to a turn that was cut.
- It has no tool to make pictures, and the tokens of its helpers are counted a little low.
- Fennec does not install, bundle nor update the program.
