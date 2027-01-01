---
status: accepted
date: "2027-01-01"
---

# Servers run from the folder of the user

## Context and problem statement

To see a project work, the user starts its server by hand in a terminal, and the agent cannot do it: a command on the
machine is waited for until it ends. Where does a server run, who starts it, and where is it kept?

## Considered options

1. In the sandbox, on the copy of the agent. It shows what the agent changed at once, but the copy has neither the
   dependencies, the services nor the settings of the user, and each session needs its own.
2. On the machine, from the folder of the user, as they do it by hand.
3. A file in the repository that says what to start, run when a session opens.

## Decision outcome

Option 2.

- **It belongs to the project**, not to a session: its port can only be taken once.
- **The user starts it.** The agent can only offer one, and is asked about each time: a server goes on, so a word for the
  whole session would say nothing about when it ends.
- **The list is with the data of Fennec.** In the repository, the agent could change a command that the user trusted.
- **The files of the project are read, never run**, to find what can be started.
- **It ends with Fennec**, with all that it started, and does not come back by itself.

### Consequences

- What the agent changed is not seen before it is accepted. The preview stays for that. Running the same list on the copy,
  in the sandbox, can come later if it is missed.
- A server that puts itself in the background leaves its group, and Fennec no longer stops it.
