---
status: accepted
date: "2026-12-31"
---

# A session follows a workflow, and a step is done once per part

## Context and problem statement

Workflows only served the factory: a team of agents took a work from the first step to the last, on what the user had
written once. A chapter, a picture and a piece of code are made the same way: agree on what is wanted, then for each part
do it and have it read again, then look at the whole. A session already does the first part of this (questions, plan,
corrections, approval), and a workflow does the last. Neither did the middle one: a step was done once, whatever the plan
held. How does a session hand its plan to a team, and how does a team work on several parts?

## Considered options

1. The factory learns to ask questions and to plan. The same exchange would then exist twice.
2. A session starts a work of the factory and waits for it. Its files, its questions and its result would live in another
   conversation than the one the user is in.
3. A team is lent to the session. The conversation stays the same; the steps of the workflow replace the tasks of its plan
   once it is approved.

For the parts, a loop could be read while the work goes on, or written out before it starts.

## Decision outcome

Option 3, with the loop written out before the start.

- A step can be done once for each part. Such steps follow each other: a step done once never stands between two of them.
- The parts are the tasks of the approved plan. When the work starts, each step done for each part is copied once per part.
  The order between parts is the one of the plan: chapters wait for each other, pictures do not. What runs the steps then
  knows nothing of parts.
- A refusal only undoes the part it is about, and what looks at the whole. A step that looks at the whole names the parts
  it refuses. When it names none, the user is called.
- Two refusals of the same step call the user, instead of two in the whole work.
- The team and the workflow are copied when the user approves. The factory paused, or an agent at rest, does not hold a
  session.
- The agent of the session comes back once the team is done, and is told what they did.
- The user looks at the parts at the end, and sends back the ones they want. No file goes to their folder before.

### Consequences

- Having a team no longer means belonging to the factory. `Conversation::is_work` tells it.
- A plan has at most 40 parts.
- When the next step can refuse a result, nobody else reads it before. A command that proves it always runs.
- Parts are done one after the other, even independent ones: there is one model on the card.
