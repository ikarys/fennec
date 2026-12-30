---
status: accepted
date: "2026-12-31"
---

# Start again from scratch, in the same repository

## Context and problem statement

The first Fennec grew around the review of code: plans, gates, rules, badges, a graph of workflows. It asked its user to
read a lot. A new one was written from scratch from 2026-12-23 on, around another promise: hand work over, leave, and
come back to a result one can check. It shares no code with the first one. Where does it live?

## Considered options

1. Merge both codes. They have two engines, two servers and two pages: everything would conflict, for nothing to keep.
2. Archive this repository and publish the new one elsewhere. The name, the address, the releases, the installer, the CI
   and the site would all be made again.
3. Replace the content of this repository, with the history of the new one.

## Decision outcome

Option 3. The last state of the first Fennec stays on the branch `legacy` and the tag `legacy-final`.

### Consequences

- Records 0001 to 0009 are about the first Fennec: they explain its code, on `legacy`, and bind nothing here.
- Sessions, settings and command line of the first one are not carried over. Its data stays where it was.
- macOS is no longer supported: the sandbox is `bubblewrap`, which only exists on Linux.
- The user guide is gone with what it described: the README holds what there is to know for now.
