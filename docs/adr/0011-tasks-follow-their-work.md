---
status: accepted
date: "2026-12-31"
---

# Tasks follow their work

## Context and problem statement

The factory could do work, but nothing held what was still to be done: a work only existed once it was given to an agent.
Its user kept that list in another program. The first Fennec had such a list (record 0006): an idea became a task, with a
sheet of required fields, ten statuses, five tabs and a queue for the night. It was more to fill in than to do. What is
the least that holds what is to be done, and says where it stands?

## Considered options

1. A task with its own status, changed by the user and by what happens to its work. Two places then say where a work
   stands, and each new event is one more occasion for them to disagree.
2. A conversation that exists before it is given. A list of things to do would be made of conversations that say nothing,
   each with its copies, and every rule about conversations would have one more exception.
3. A task that only keeps the conversation it was given to, and whether it is done. Where it stands is read from that
   conversation each time it is shown.

## Decision outcome

Option 3. A task has a title, a note, a project, a link and a date when it is done: nothing else is stored.

- It goes to an agent, to a workflow or to a session of the user.
- Accepting all the files of its work ticks it: that was already the decision of the user. In a session files are accepted
  several times along the way, so only the user ticks its task.
- A conversation that is gone, dropped or stopped with nothing to decide puts its task back to do. When the user drops
  the changes because they did the rest themselves, they say so, and the task is ticked.

The board is a list by project, or columns. The place of a card in the columns is read the same way: to do, under way, for
you, done. The user can add columns, each with who takes what is dropped there: an agent, several, or a workflow. Such a
column gathers what they have. It is not a stage: workflows already say who comes after whom, and a second way to say it
would disagree with them. A card given to a workflow goes from column to column by itself. Only the takers of each column
are stored.

### Consequences

- What the user gives from the factory is always a task. The call that gave a work without one is gone.
- Works that agents wake up for have no task: they are apart on the screen, with the ones given before this version.
- A work that a task no longer shows, because the task was removed or ticked meanwhile, is shown on its own as long as it
  runs or waits.
- An agent that may commit alone closes its task alone.
