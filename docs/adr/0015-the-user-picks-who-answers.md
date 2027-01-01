---
status: accepted
date: "2027-01-01"
---

# The user picks who answers in a session

## Context and problem statement

A session had one agent, which does everything. Asked to think, it sometimes built; asked why, it sometimes fixed. Other
tools have modes or agents for this, such as a planner. How does the user get them, and their own ones, without a second
team to keep, without the start of the prompt changing at each switch, and with "changes nothing" being a fact?

## Considered options

1. Other instructions at the start of the prompt for each agent. It is the usual way, and has the model server read the
   whole session again at each change.
2. A session, or a hidden sub-agent, for each one. It starts without what was said, and pays to be told.
3. The same session goes on, and the message of the user says who answers from now on.

## Decision outcome

Option 3.

- **Three come with Fennec**: Build, Plan and Ask. Each gives what the others do not: work, a discussion that ends on a plan,
  an answer with its proof. Others are for the user to write.
- **One team.** Those of the user are the agents of the factory that have a mission. Files of other tools, such as
  `.claude/agents`, are not read.
- **Who it is goes with the message**, once, and again when it was summed up or is far behind. The start of the prompt and
  the list of tools do not move.
- **Its rights are held by Fennec, not by its instructions.** Without the right to write, its turn runs on a copy that is
  dropped. A tool that acts is refused when it is called: taking it off the list would change the start of the prompt.
- **A turn keeps who it started with.** What the user says after they picked someone else waits for the end of that turn.
  Read midway, it was done by the one who only reads, and lost.
- **Go goes back to Build**, which is told that the limits are over.
- **The model is the one of the session**, unless the agent has its own, which leaves with it.

### Consequences

- Asked to fix something, one who only reads says that Build does it. A model that edits all the same is contradicted under
  its answer: Fennec says that nothing was kept. It sees the files changed by a tool, not those a command wrote.
- It works the same for Claude Code and Codex, which were tried for real.
- An agent cannot start from nothing, nor call another one. To add only if it is missed.
