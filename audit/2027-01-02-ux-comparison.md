# Fennec next to five other coding agents: a user's trial

2027-01-02, Fennec v0.11.0. Written by Claude Code (claude-opus-5-6). Fennec was used in a headless browser, without reading its code or its documentation.
The others were used in a terminal or a browser, with their built-in help only.

Same small project for all (a Python reading list with two planted bugs), same requests: a question about the ids, a fix with a test, a search command,
a stop, a refusal. Glimmer did the Fennec part on its own at the same time: see [the second tester](#the-second-tester).

| Tool | Version | Stars | Model used |
|---|---|---|---|
| Fennec | 0.11.0 | - | Muse Glimmer 1.5 30B |
| opencode | 2.6.6 | 239k | Glimmer |
| Claude Code | 2.1.354 | 161k | Sonnet, safe mode |
| Codex | 0.180.0 | 141k | Glimmer, no OpenAI account |
| pi | 1.12.0 | 131k | Glimmer |
| OpenHands | 1.60.1 | 97k | Glimmer, in Docker |

## In short

- **I found nothing like "Hand over" in the five others**: a real question first, a plan, a Go, then a result with its proof and "3 choices I made without you".
- **Fennec is the only one that works on a copy.** Codex, opencode, pi and OpenHands edited my folder directly. Claude Code asked first, in manual mode.
- **Fennec loses on what surrounds the work**: undoing a refusal, seeing what each session waits for, keeping the decision buttons in view.
- Its themes are good, but choosing one is better done in Codex and opencode.

## What to do, best value first

Effort is a guess from the outside: S is hours, M a day or two, L more.

| # | Change | Why | Seen in | Effort |
|---|---|---|---|---|
| 1 | Keep the action buttons in view (Go, Confirm & commit), and fold the check command to one line | At 1440x900 with the terminal open, 14 lines of shell push Go under the edge. The chat already has such a bar, always in view | Fennec's plan and result | S |
| 2 | Fix the text that leaves its card when "Evidence" is open in a narrow column | At 800 px wide, the text ends 251 px outside the card | bug 1 below | S |
| 3 | "Put in my folder" refused: name the session that changed the files | It accuses the user of a change made by another session | bug 2 below | S |
| 4 | Undo after "Discard" | The work is gone for good after one confirmation | opencode `/undo` and `/redo` | M |
| 5 | "Waiting for you" shows the question or the decision, and takes the answer there | Today only a title: each session must be opened to know what it wants | Claude Code agents screen, Codex command center | M |
| 6 | Say how much was proved: "2 of 7 tests" | "Verified by Fennec" stood on 2 tests out of 7. All 7 did pass when I ran them | Fennec's result | S to M |
| 7 | Show a sent line comment as a comment: file, line, text | It comes back as raw text with its backticks and `>` in a big orange block | Fennec's chat | S |
| 8 | Theme list with live preview, on a sample of chat and diff | One must choose, look, come back | Codex, opencode | S |
| 9 | Open the split view by itself on a wide screen when files wait | At 1920 px, about 450 px stay empty on the right; the split view (V) fills them but must be found | Claude Code's `/diff` panel | S |
| 10 | "1 failed" becomes quiet once the agent repaired it | Red on a turn that ended well reads as a problem | Fennec's chat | S |
| 11 | Option: credit the model in the commit (`Assisted-by`) | Commit 8158e47, written by Glimmer, says nothing of it | The user's own rule | S |
| 12 | Skills on or off per folder | 59 are on for a Python script, many for Unity: 3.9k tokens in each request | Fennec's settings | M |
| 13 | Tasks at a set time or on an event | It is the thesis itself, work done while away. I saw no such thing in the Factory | OpenHands, opencode `/automation` | L |
| 14 | A colour-blind theme for diffs | Green and red carry everything today | Claude Code | S |
| 15 | Export a session as one HTML page | To show a piece of work to somebody | pi `--export` | M |

If only three: **1, 4, 5**. The two bugs (2, 3) are small.

## Fennec

**Liked**

- The cycle: private copy, coloured diff, comment on a line, corrected in 7 s, commit message written for me, commit, "Take back" still there.
- Hand over: the question ("Should an id ever be reused?") had numbered answers and their consequences. Three tasks, one minute, right result.
- It says what is doubtful by itself: "Worth a look: an empty query matches every book".
- "You can leave, this page will call you".
- The composer: `/`, `@`, `#`, `!`, the next request proposed with Tab, the context bar that opens to show what fills it.
- Light start: 11 to 12k tokens at the first question, about half of opencode (23k). Only pi does better (7k).
- Works at 800 and 400 px. The Desert theme is like no other tool's.

**Disliked, or missing**

- Everything in the table above.
- "17k of 200k", while the model menu says 256k. Nothing explains the gap at first sight.
- Asked for ids "never used twice", it advised the answer that allows it. That is the model, but the card says "(advised)" with Fennec's voice.
- Rail icons have no words, only a tooltip after a wait. Two sessions named nearly alike ("Book ID…", "Book IDs…") cannot be told apart in the list.
- Settings stop at 920 px; Machine and Sessions open on a bare line of text while they read.
- No side-by-side diff.

**Bugs**

1. Result tab, window 800 px wide (or the terminal open), "3 choices I made without you" open, then open "Evidence": the texts of the card are cut on the
   right. Measured: text to 1034 px, card to 783 px.
2. Two sessions on one folder: the first puts its files there, then the second says "0 files put in… Not replaced, because **you** changed it meanwhile".
   It was the other session. Refusing is right, and "Bring up to date" is offered; the sentence should name the session.
3. Four errors in the console at each first load. Glimmer saw them as 401, before the key is given.

Changed since, on `fix/trial-findings`: 1 to 4; 5 in part (the question shows, it is answered in the session); 6 another way (a plan now runs all the tests, instead of a count). The cause of 2 was a style of the Factory that reached the result.
In the column, a session that waits now says what for, and the ones where nothing happened for a week are folded.

## Three things the first version of this report missed

**No plugins.** All four terminal tools have them (`claude plugin`, `codex plugin`, `opencode plugin`, `pi install`).
I did not miss them during the trial: skills, MCP servers, commands, workflows and themes cover what I wanted to add.
What is missing is the package, one thing to install, share and turn off that brings all of these together. I would build that, and
nothing that runs the code of a third party in the page or in the server: Fennec's promise is that what was not read
does not run outside of the sandbox.

**No two sessions side by side.** This is the larger lack. Fennec is made to have several works going, yet shows one.
The place beside the chat already takes the files, the preview, a server or the terminal: it should take a session too.
In a terminal tool, tmux does it. I saw no split of two live chats in OpenHands or in the command center of Codex, which
only previews: Fennec would be ahead.

**The column of sessions.** Dense, quick, with a search that reads the chats, a count of what waits, groups, and keys: a good base.
What slowed me down:

- A line says that a session waits, by a drawing, not what for. One must open it.
- Titles are cut at about 25 characters, and two close ones look the same ("Book ID…", "Book IDs…").
- A project takes a heading even for one session, and old sessions weigh as much as those of today.
- At 800 px the four filters take two lines.
- Rename, archive and delete only show under the mouse, over the end of the title.

## The others

| | Does well | Does badly |
|---|---|---|
| **Claude Code** | Diff beside the chat with "ask" per file. Agents screen: each session with its question, space to reply. `/rewind`, `/btw`, `/context`. Interrupted prompt comes back in the input | Asks to approve a Python script instead of showing a diff, so `/rewind` then says "Code changes unknown". The mode went back to auto after a resume. Diff panel hides tests. Works in the real folder |
| **Codex** | Command center: list, live preview, "Needs you". Best theme picker. Permissions told in sentences | Edited files when only asked a question. "Ask for approval" still edits freely. Two pieces of work mixed in one diff. First screen is a login |
| **opencode** | Calm screen with a useful right column. `/undo` lists the files and gives the prompt back. Tens of themes. Follows the user's rules and language | Made a branch, committed and tried to push without asking (the user's rules invite it, no guard stops it). The diff view failed after that commit. `/undo` left the commit there |
| **pi** | Lightest. `/tree`: the conversation as branches. One-line footer with everything. HTML export | No permission, no sandbox, no review found. Bits of thinking in the answers with this model |
| **OpenHands** | Runs other agents too (Claude Code, Codex, pi…). Ready-made automations. Files, commits, terminal, browser and usage beside the chat. Clear git menu | Telemetry ticked in advance. First try: "Error" and no reason, while the log had it. A chat keeps the old model address after the setting is corrected. Model form of about 50 fields. Home full of advertising for automations |

## Worth taking, for the look and the feel

- A list on the left, a live preview on the right, to go through what waits (Codex).
- A theme that changes the page while the arrow keys move (Codex, opencode).
- The prompt given back after a stop or an undo (Claude Code, opencode).
- Tabs of the side panel as icons, the chosen one alone with its word (OpenHands).

## Not to be copied

- Changing files when a question was asked. Fennec answered and changed nothing.
- A permission name that promises more than it does.
- An error without its reason, or a setting that does not reach the open chat and does not say so.
- Marketing, telemetry ticked in advance and update reminders inside a work tool.
- Every option on one page "for advanced users".
- Grey cards on grey: OpenHands looks tidy and nothing stands out.

## The second tester

Glimmer (Muse Glimmer 1.5 30B, through opencode and a headless browser) had the same brief and gave Fennec **8 / 10**. Its report:
`~/tmp/fennec-compare/glimmer/report.md`. It did not try Hand over.

| It says | Checked |
|---|---|
| The promise of the private copy is kept, diffs are readable, errors are honest, a refusal is confirmed | Agreed |
| "0 files put in… because you changed it meanwhile" looked like a failure | **True, and worth fixing**: see bug 2 |
| No Stop button while it writes | Wrong: the red square is in its own screenshot 33. It took the keys for the only way, which says that the square is not obvious |
| No comment on a line | Wrong: I used it. It was not found, so it is not obvious either |
| Typing `s` in the message box should stop the agent | No: one must be able to type an "s". The hint could name the key that works there |
| Rail icons tell little | Agreed |
| The bar with the decision hides the chat | I disagree: it is what the Plan and Result tabs lack |

This morning's report by the same model said that an empty message gives no sign. The Send button is now disabled, so this is settled.

## Limits

- Claude judges Claude Code here, and had seen Fennec before: not a naive tester. Claude Code ran on Sonnet, the others on a smaller local model, so faults
  of the model and of the tool mix. Codex without an account is not the Codex most people have.
- One small project, one short session each. The graphics card was shared: no speed is compared.
- Not tried in Fennec: Preview, Servers, Fork, attachments, a team in Hand over. The Factory was only looked at; for real work there, see
  `2027-01-01-factory-user-report.md`.
- Screenshots of Fennec and OpenHands: `~/tmp/fennec-compare/shots/`. None was kept of the terminal tools.

Tools: Claude Code (claude-opus-5-6), opencode with Muse Glimmer 1.5 30B (second tester).
