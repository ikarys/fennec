---
status: accepted
date: "2027-01-01"
---

# The user keeps what goes from one session to the next

## Context and problem statement

A session starts with nothing: the user says again how they work, what was decided for a project, and which trails were
refused on a subject that is in no folder, such as the style of their pictures. How does a session know it, without
costing tokens to all the others, and without giving what a model writes a way into every later session?

## Considered options

1. Look in the old sessions, or in a memory server, at each message. It costs tokens and time each time, brings back what
   was only true for a day, and what comes back changes the start of the prompt, which the model server then reads again.
2. Let the agent write its memory by itself, as others do. Nobody sees what it holds, it grows, and one page that tricks
   the agent once then speaks in every session.
3. Short sheets of facts. The agent proposes, and only the user keeps, corrects, moves and forgets.

## Decision outcome

Option 3.

- **Three kinds of sheets**: the user, told in every session; a project (its repository, or its folder), told in its own
  sessions; a subject the user names, of which one line is told, and which the agent reads when it is the subject.
- **Small by its limits**: a fact is one sentence of 200 characters, with 10 facts on the user, 20 on any other sheet, and 20
  subjects. The settings say what it costs. Nothing is forgotten on its own: a full sheet is for the user to sort.
- **Proposed under the answer.** The agent ends an answer with a mark, which the page shows as a question: keep, correct, or
  not. To ignore it keeps nothing, and nothing interrupts. `/remember` and the settings write a fact without the model.
- **Frozen for a session.** What is told is settled at the first turn. What is kept meanwhile counts for the next ones: to
  change the start of a prompt has all of it read again. The sheets of the subjects are files, read when they are needed,
  so these are up to date.
- **Earlier sessions** are read on demand: the user ticks up to ten, and a new session proposes facts from them, by the
  same lines.
- **For whoever talks with the user**: our engine, Claude Code and Codex alike. Who judges a work, and the agents of the
  factory, are told nothing of it.

### Consequences

- What the user never clicks on is not remembered. It is the price of a memory one can trust.
- A subject is read only if the model sees that it matches. With a description, the model we run opened the right sheet 26
  times out of 26, with the name alone 24: so a proposal for a new subject says what it covers.
- A fact that was kept is believed in every session it is told in, and the agent, whose sandbox has the network, can read
  every subject. See `SECURITY.md`.
- It is in `memory.json`, in clear. It is not shared with other tools.
