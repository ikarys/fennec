<p align="center">
  <img src="docs/images/brand/emblem.png" width="140" alt="">
</p>

# Fennec

[![Vibecoding Convention](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/ikarys/fennec/main/audit/status.json)](VIBECODING.md)

Hand real work to an agent on the local model, leave, and come back to something worth keeping: it works on a
private copy, proves what it did, and nothing reaches your files or your repository before you say so.

Status: early, on Linux (on Windows, through WSL2). One Rust binary, AGPL-3.0. It is largely written with AI models,
openly: [VIBECODING.md](VIBECODING.md) says which ones and [VERIFICATION.md](VERIFICATION.md) how to check the result.

## Install

Needed: Linux, `bwrap`, `git`, `rg` ([ripgrep](https://github.com/BurntSushi/ripgrep)) and a model
server that speaks the OpenAI API, or [Claude Code or Codex](#claude-code-and-codex) with your own plan.

```
curl -fsSL https://raw.githubusercontent.com/ikarys/fennec/main/install.sh | sh
```

The script checks the latest release, puts it in `~/.local/bin` and starts it as a systemd user service. It then tells
how to read the address to open. That address ends with a key that each browser needs once: without it, what the agent
runs could use the page in your place. The key stays the same, in `key` of the data folder.

The service is driven with `fennec service` and one of these words:

| Word | Does |
|---|---|
| `status` | Says whether it is installed, whether it runs, and where. Its exit code is 0 when it runs, 3 when it is stopped, 4 when it is not installed |
| `start`, `stop`, `restart` | What they say |
| `install` | Writes the service for this binary, with the `PATH` of your shell, and starts it, now and at each login. A service that exists is left as it is |
| `uninstall` | Stops it and removes its file, never your data nor the program. A file that you changed is left in place, and it says so |

It needs systemd with a user session. Without one, run `fennec serve`.

**Coming from version 0.11 or before?** This is another program, written from scratch, on another port: 4780. It does
not read the sessions and settings of the first one, which stay in `~/.local/share/fennec`. Its last state is on the
branch [`legacy`](https://github.com/ikarys/fennec/tree/legacy), and `FENNEC_VERSION=v0.11.0` before `sh` installs it
again.

### From the sources

With Rust, Node and [just](https://just.systems), from the root of the repository, then open the address it prints:

```
just dev
```

`just check` runs the format, the lints and every test. `just release` builds `target/release/fennec`, one file that
holds the page too, and `just install` puts it in place of the one that is installed.

### What it finds on the machine

To see the web pages it makes, the agent also needs a Playwright `chromium_headless_shell` in
`~/.cache/ms-playwright`, `playwright-core` in the npx cache (`npx playwright install chromium` once gives both), and
a model that reads images. Without them it works, but it cannot look at its pages.

| Variable | Default |
|---|---|
| `FENNEC_PORT` | `4780` |
| `FENNEC_DATA` | `~/.local/share/new-fennec` |
| `FENNEC_MODEL_URL` | the usual ports of this machine, see below |
| `FENNEC_IMAGE_MODEL` | none: the model whose server says it makes pictures, one that can also change a picture first |
| `FENNEC_CONTEXT` | none: the number of tokens the server gives |

### The model servers

Any server that speaks the OpenAI API will do: [llama-swap](https://github.com/mostlygeek/llama-swap),
[llama.cpp](https://github.com/ggml-org/llama.cpp), vLLM, Ollama, LM Studio… On its usual port of this machine (8080,
8000, 11434 or 1234), there is nothing to set. Otherwise give its address, or several between spaces:

```
FENNEC_MODEL_URL="http://127.0.0.1:9000/v1 http://192.168.1.20:8080/v1"
```

Servers can also be added from the page, in Settings > Models, with an API key when they want one (OpenRouter, OpenAI,
Mistral…). The key goes in `Authorization: Bearer`. For a server that wants it elsewhere, like a LiteLLM behind a
gateway, pick "Headers" instead: the ones you write, such as `x-litellm-api-key`, are sent in its place. The ones of
`FENNEC_MODEL_URL` come first and the ones of the page after. When two servers have a model of the same name, the first
one answers.

A server of the Internet, or one with a key, starts with no model in the menus: tick the ones you want. Its models carry
its name there, and Fennec never takes one by itself. What you ask, and the files the agent reads, then go to that
server. The key does not: the agent works in a sandbox whose shell could read it, so it is given an address of Fennec
that lasts one turn, and Fennec passes its requests on with the key.

Fennec reads `/v1/models` on each and puts the lists together. A request names its model, and loading it is the business
of its server: with one that swaps, like llama-swap or llama.cpp with several models, the agent can have a picture made
by another model than its own, on a graphics card that only holds one.

A model that holds less than 8,192 tokens is not offered: it could not even read the tools.

A server may say a lot of its models (`status`, `architecture`, `context_length`, `reasoning`) or only their names. What
it does not say can be set:

What follows can be set from the page too, see [Settings](#settings). What is picked there wins, and the variable counts
until then.

- `FENNEC_CONTEXT`: how many tokens a model holds. Without it Fennec counts on 200,000 until the server refuses, and
  some servers, instead of refusing, drop the start of the conversation without a word.
- `FENNEC_IMAGE_MODEL`: the name of the model that makes pictures, on `/v1/images/generations`. To change a picture
  and keep the rest of it ("the same, but as a photo"), the agent starts from the picture itself, on `/v1/images/edits`:
  a server without that call only makes new ones, and the agent says so.

### Claude Code and Codex

A session can also be given to Claude Code or to Codex, with the plan you already have. Install the program yourself
(under WSL, in Linux: the one of Windows is not used), then press "Log in" in Settings > Agents: its own login runs there,
in a terminal. That login is apart from the one you use elsewhere, and Fennec never reads it. The button in
the line that says what answers then has a Provider part, Fennec first, beside the models and the efforts of the one you pick.
None is ever taken without you: what you ask and the files it reads go to Anthropic or to OpenAI.

It works as Fennec's own engine does: on the copy, in the sandbox, with the same review, commit and way back. You can go
from one of its models to a local one and back in the same session. What changes:

- Your own settings, hooks, servers and sessions of that program are not used, nor the ones of the repository. It gets the
  `AGENTS.md` of the project, your skills and your MCP tools from Fennec.
- It cannot make pictures.
- Its limits are the ones of your plan, and what it says when one is reached is shown as it is.
- Codex only takes tools when its session starts. When you lend it a new one, it starts again from what was said.

Tested with Claude Code 2.1.354 and Codex 0.180.0.

## The flow

1. Talk normally. A greeting gets an answer, nothing else. When it needs you to pick, it asks on a card, with ready
   answers and a picture when seeing helps to choose. A request that can be read in several ways that would look
   different is made in each of them, three at most: click the picture of the version you want, it takes the place
   of your files and the others are removed.
2. Ask for something big, or press "Hand over" under the line: it does not start yet. It asks what it
   is missing, all at once, then shows a plan: the goal, the proof, its limits, and the tasks. Correct it as long as
   you like: nothing is built before you approve. Hand over asks who does it: one agent, or a
   [workflow](#a-workflow-in-a-session).
3. Press Go once, and leave. A restart or a model outage pauses the work, which then goes on by itself. One work runs
   at a time, or up to eight: *Works at once*, on the board of the tasks.
4. It calls you when it is finished, blocked or off track.
5. Decide in the session. In a git repository the files come as a commit proposal: what they hold together, the
   files to stage, what changed in each, and a message to correct. Elsewhere, you put the files in your folder.
   In a talk, one line above the message asks it, and goes away once you decided or while the agent works. The ticked
   file under the line spares you the question: "accept in this session", or "always accept in this folder". It is then
   lit, and files go in place after each answer, without a commit. You can also choose it before the first message, beside
   Go, or with "Always, in this session" where the question is asked. Still asked: a file you changed meanwhile, what other agents
   obey (`AGENTS.md`, `CLAUDE.md`, `SKILL.md`, `.claude/`, `.codex/`), and the commit at the end of a planned work.
   When you changed a file that waits, **Bring up to date** puts your changes under those of the agent: lines that
   disagree go to the agent, and a proved work is proved again. Your folder does not change meanwhile.
   A file you opened counts as read. When the agent changes it again, the list says so and it opens on what is new;
   all its changes, or those since your last request, are one choice away.
   Without a folder nothing is asked: Preview and Files show them, and say where they are.
   Preview lists what can be looked at by name, as icons or as large icons, as in a file explorer.
   Nothing opens before you pick it. On a wide screen, `v` puts it beside the chat: the files the agent speaks of open
   there, until you close it or press the Preview part.
   Ask for a mock-up of several screens and they stand side by side on a board: the wheel zooms, a drag moves it, a click
   opens one screen at its size, to try it and follow its links. Flows or versions are rows. Nothing of it goes in your
   folder.

The `AGENTS.md` at the root of a folder is given to the agent with each message, in your version, 32 KB at most: the
title line says so. What the agent writes in it counts once you accept it.

### Who you talk to

The portrait in the line, before the model, says who answers. Press it to pick another one: it stays until you change, and
signs its answers.

| | What it does |
|---|---|
| **Build** | What you ask. It is there when a session starts |
| **Plan** | Thinks the work through with you, says what is missing or risky, compares the ways to do it. Ends on the usual plan: Go gives the work to Build |
| **Ask** | Answers a question on the project and shows what proves it. For a bug: the cause, and the fix in words |
| **Your team** | The agents of the [factory](#the-factory) that have a mission, with the rights and the model on their page. **New agent** makes one: to talk to it, a mission is enough |

Plan and Ask change no file, whatever the model does: they work on a copy that is dropped after the answer, and only the
pictures they show you are kept. To have something changed, go back to Build: it knows all that was said. What you say
after a change of agent waits for the one you picked. They work the same with Claude Code and Codex.

### A workflow in a session

For what is made of parts: the chapters of a story, the pictures of a series, the tasks of a feature. A team does each
part, has it read by somebody else, then looks at the whole. You frame it, leave, and decide.

1. Write what you want, press "Hand over" and pick a workflow. These are ready to add, with the agents they need, and `Quick fix`, which has no parts:

   | Workflow | Once | For each part | At the end |
   |---|---|---|---|
   | Feature | a design, when there is a screen | code, then a review | the tests |
   | Long text | the characters, the tone and the plot, in a file | written, then read against that file | the whole is read, and a chapter can go back |
   | Image series | a reference picture, which you approve | drawn from it, then checked | you, in front of all of them |

2. The plan has a line per part, and a brief that everyone gets. Correct it by talking, then press Go.
3. A part that is stuck does not stop those that do not need it. After two refusals of the same step, you are called.
   When the proof itself is wrong, say so: it is corrected everywhere in the plan, and the log tells it.
4. At the end a board shows what each part gave. Keep it all, or tick what to do again and say why: the other parts stay
   as they are. Nothing goes in your folder before you say "All good".
5. The session goes on with its own agent, who knows what the team made.

The steps, and which ones are done for each part, are changed in the drawing of the workflow, in the factory.

### On your machine

The agent works in a sandbox. For what only your machine can do, there are two ways out, and both need you:

- **It asks.** The exact command shows above the line. Run lets it go, in your folder and with your rights, and the
  agent reads the result. Refuse tells the agent no.
  Choose *Session, except risky* in the “Don’t ask again for” dropdown and commands run behind a fence from then
  on: they read your files, and change or delete those of your folder. The network, services, Docker, commits
  and files elsewhere are still asked, and your secrets stay hidden. A shield in the line shows it is on, and
  turns it off. You can also allow one risky command, to the letter, until the session ends; not when it uses
  a file the agent can change. Choose *This command, any arguments* and the same programs run again without a
  card, their arguments free: not when an argument can hide a program, such as a shell, a substitution or a
  file of the agent. Choose *All commands* and every command runs for the session, even a risky one; a password
  still goes to the terminal, and a server is still asked. Asking again in the line takes every one of these
  back.
- **▶ on a block of commands** opens a terminal on the right and runs it there. The agent does not see this terminal.
  A command with `sudo` only goes there: you type your password in it, and Fennec keeps nothing of what is typed.

And there is a way in, for you: **`!` and a command**, first in the message, runs it at once, in your folder and with your
rights. What it prints shows in the chat, and the agent reads it with your next message: nothing that should stay secret,
above all with a model that is not on your machine. It runs in your real folder, without the changes that still wait, and
the chat says so. One at a time, ten minutes at most; Stop ends it, and the last 16,000 characters are kept. With `sudo`, it
goes to the terminal. Only what you type in the line runs: a ready answer or a next step the agent proposes never does.

The terminal is bash, one by session, in your folder. Hidden, it goes on; it ends with `exit`, with the session or with
Fennec. `/work`, the name of the private copy in the sandbox, is replaced by its real place.

### Servers

▶ at the top right of a session lists the servers of its project, such as `npm run dev`:

- **Found in your files**: what `package.json`, `justfile` and `compose.yaml` can start. Fennec reads them and runs
  nothing. ▶ keeps one and starts it.
- **New server**: a name, a command, the folder it runs in, and a port if you want one, which the command gets as `PORT`.
  Without a port, its address is read in what it prints.
- **The agent can offer one.** You see its name and the whole command, and it only starts when you press Start.

A dot says that one runs or failed. Its line opens its page, shows its output, restarts it or stops it. A server belongs
to the project: all its sessions see the same one, and it goes on when you leave them. It ends with Fennec, and does not
start again by itself.

It runs from your folder, with your rights. It does not show what the agent changed before you accept it: for that, there
is the preview. The list is kept with the data of Fennec, never in your repository.

### Commands

Type `/` to call a prompt you use often. A command is a Markdown file, at the place and in the form Claude Code gives
them, so the same files serve both:

- `.claude/commands/NAME.md` in the folder of the session, for this project. It wins when both have the name;
- `~/.claude/commands/NAME.md`, for all your projects.

`/` alone shows the last five you called, what Fennec does itself, then your commands. With a few letters, it shows the
eight that match best, skills included. `/skills` lists the skills, and the words after it look one up.

`/NAME what follows` sends the text of the file, with what follows in the place of `$ARGUMENTS`, or at the end when the
file does not have it. The message keeps what you typed, and shows what the model received. `description` and
`argument-hint` are read at the top of the file. Not handled: `$1`, `` !`command` ``, `@file` and folders of commands: the
text is sent as it is, nothing in it is run. A command that counts on the tools of Claude Code will not find them here.

### Sending it elsewhere

`#` and a name, first in the message, send it somewhere else than to the agent of the session:

| You type | What happens |
| --- | --- |
| `#session what to do` | A new session starts with it, on the same folder and with the same model, and opens |
| `#sub what to do` | The same, filed under this session. It knows nothing of what was said here |
| `#task what to do` | It is added to the tasks of the project. You stay here, and the agent does not read it, even while it works |
| `#remember the fact` | It is kept for the next sessions, see below |

What you allowed for this session only is not allowed in the one that starts. Any other word after `#`, a title or `#12`,
is for the agent.

### Naming a file

`@` and a few letters, anywhere in a message, find a file by its name, then by its folder. `@` alone shows the files that
changed in the session first. What you pick writes its path, nothing more: the agent reads the file by itself. Only what
the agent can read is found: your secrets, and folders such as `node_modules`, are not in its copy.

### Skills

A skill is a folder with a `SKILL.md`: a way of working for one kind of task, with scripts or models of documents beside
it when it needs some. They are read where Claude Code keeps them, so the same folders serve both:

- `.claude/skills/NAME/` in the folder of the session, for this project. It wins when both have the name;
- `~/.claude/skills/NAME/`, for all your projects. One that is a link is followed.

The agent is only told the name and the `description` of each one, 300 characters at most: that is what decides when it
is used, and what it costs in every request. When a task matches, it reads the `SKILL.md` by itself, says which skill
it uses, and the log shows "Used the skill NAME". `/NAME what follows` tells it to use that one, and `/skills` lists them.
A command wins over a skill of the same name. The folder of a skill is shown to the agent read-only,
whole. A skill written for another tool may name tools the agent does not have: it does the same with its own, and
says what it could not do. A hundred skills at most are told.

"Make it a command", on any of your requests, writes such a file. Fennec has a few of its own, such as `/model` and `/compact`.

### What it remembers

A session starts with what you kept from the others, so that you do not say it again:

- **you**: told in every session, such as "short answers, in French";
- **a project**: told in the sessions of its repository, or of its folder;
- **a subject** you name, such as "images": one line in every session, and the agent reads the rest when it is the subject.

When you settle something that lasts, the agent asks under its answer whether to remember it: keep it, correct it first, or
not. Nothing is kept without that click, and to ignore it keeps nothing. `#remember the fact` writes one yourself, for
this project, or `#remember images: the fact` for a subject that exists. `/remember` does the same. It counts from the next session on: the one that runs keeps
what it was told at its start.

To start from what you have said already, tick old sessions in **Settings > Sessions**: "Find what to keep" opens a
session that reads them and proposes.

Ask for another session at any time ("open another session for X"): it is prepared under this one, or beside it if you say
so, with what this one knows. Read it, change it, start it or remove it. Nothing runs before you start it.

## Going back to a message

Point at a message, or reach it with Tab, to act on it:

- **Copy** its text.
- **Fork**: a new session of the same group holds all up to there, files included. The first one does not change.
- **Edit** a request, or **ask again**: what is below is dropped, and the agent's files are as they were before. What
  you accepted in your folder is never touched. The page asks first when other requests go with it.

A message from before this existed, or a work of the factory, can only be copied.

Add files with the paperclip, paste a picture in the line, or drop any file on it. A picture shows as a thumbnail that opens
large, any other file by its name; the cross takes it off the message. A file can go without a word. Files are kept
in `.fennec/` of the agent's copy, at most 25 MB each. The agent reads them before it answers, and sees a picture
when its model can. Adding one before the first message starts the session.

To answer one passage, select it in the chat and press **Reply**: it goes in the line as a quote, and you write
under it. Do it again for each passage you answer.

## The model and its effort

Pick them next to "Say": they hold for the session, from the next message on, and the next new session starts with
them. An agent of the factory has its own, on its page.

- The models are the ones of your [model servers](#the-model-servers). Without a choice, the one that is loaded answers,
  else the first.
- [Claude Code and Codex](#claude-code-and-codex) have their own, shown once you pick that provider. When you are logged out of it, the session says so at once.
- A model that is not loaded is loaded when its turn comes, not when you pick it. The page says so, when its server tells.
- When the server of the model you chose stops, Fennec waits for it: no other model answers in its place.
- The efforts are the ones its server tells, else the ones the model really tells apart, known once it has been loaded a
  first time, behind llama-swap too. A server that gives neither has no such menu.

## Sessions

Every session stands under its project, the folder it works in, and in a group when you make some. Drag a project to
move it, a session to change its group or to put it under another one; the menu on the title line does the same from
the keyboard. There is one level, inside one project, and it only sorts: a session under another one does not see what
is said there. A pinned project stays at the top.

Rename a session, archive it or delete it from its line in the tree, or beside its title:

- The name you give stays: neither a message nor a plan replaces it.
- An archived session leaves the tree and no longer calls you. "Archived" and any search still find it. It comes back
  with the button, or by itself as soon as something is said in it.
- A whole project goes to the archive from its line, and comes back from "Archived" with its place, its pin and its
  groups. Starting a session in its folder brings it back too.
- Deleting is final. The question says what goes with the session, files you did not accept included. Your folder is not
  touched.

## Settings

The last button of the bar on the left. Looks are kept on each browser: the theme (night, day, or the one of the
computer), the size of everything, the font of the text and the font of the code (any font of the computer).

The rest is kept by Fennec, in its data folder:

- **Models** (`models.json`): the agents to log in to, the providers to ask, with their keys, which models the menus offer, the name of each and
  how many tokens it holds, the ones added by hand, the one that makes pictures, what new sessions start
  with, and what refines a task.
  What is picked here wins over `FENNEC_IMAGE_MODEL` and `FENNEC_CONTEXT`. The servers of `FENNEC_MODEL_URL` stay.
- **Skills** (`skills.json`): the ones the agent is not told of. `/NAME` still calls them. The screen says what the
  others cost in every request.
- **Memory** (`memory.json`): all that is kept between sessions, what it costs, and the session each fact comes from. Change,
  move or forget anything there.
- **Sessions**: how many there are, how many are archived and what each one takes on the disk, with what
  takes the room in the large ones: earlier versions of the files, or copies of the folder. Tick several to find what
  to keep from them, archive them or delete them for good. A session under way cannot be ticked.
- **MCP** (`mcp.json`): programs that lend their tools to the agent, at an address or started by a command. The ones
  of Claude Code are imported in one click. Tools that say they only read are ticked, the others wait for you. Fennec
  calls them itself, outside of the sandbox: the agent sees neither the address nor the token, but what a ticked tool
  does is real, and taking the files back does not undo it. A request that may not write and run commands only gets
  the ones that read, and one that acts is refused while a plan waits for your word; who judges a work gets none. The
  screen says what they cost in every request.
  A server is opened by an API key, by headers of your choice, or by OAuth: Connect opens its login page, which comes
  back to Fennec. There is nothing to give, Fennec registers there by itself and renews the login. A client ID, with or
  without a secret, is only for a server that refuses this. What is kept is never shown again: left empty in Edit, it
  stays. All of it is in clear in `mcp.json`, which the agent cannot read.

Every colour is written once, as `light-dark(day, night)` in `web/src/app/base.css`: a theme only sets
`color-scheme`.

## The factory

The second screen of the bar on the left: agents that work without a session. You set them up, leave, and come back
to decide. It opens on your tasks. "Start with a ready team" hires five of them and two workflows.
A session can follow a workflow too: [how](#a-workflow-in-a-session).

- **A task** is what is to be done: a title, a note, a project. Keep it for later, or give it to an agent, a workflow or
  a session with you. Where it stands is read from what it started, and accepting all the files of its work ticks it.
- **A quick note** (`q` on any screen, `Alt Q` while you write) is a task for nobody yet, in the project you are in.
  Closing the window keeps what you typed. Paste a Markdown list, and it also offers one task for each item: what is
  under an item goes with it, and what is ticked is left out.
- **Refine**, on the page of a task, makes it ready for an agent, without starting it. The model of new sessions, or the
  one you pick for that in Settings > Agents, reads a copy of the project, and proposes a title and a note: what is wanted, where to look, when it is finished, what not to
  touch. It asks you what only you can settle, and says so when the task is done already or is several in one. Nothing
  is replaced until you press "Use it".
- The tasks are a list by project, or columns: to do, under way, for you, done. "Clean" puts what is done out of sight,
  in the project you look at or in all of them: nothing is removed. Add a column with who takes what you drop there: an
  agent, several (the first one free takes it), or a workflow.
- **An agent** has a mission, a way to know it is done, and rights: write in a private copy, run commands, commit
  without you. It starts when you give it work, at each commit, every 15 minutes, every night or every Monday.
- **A workflow** is a drawing: who works after whom, and who gets back what is refused. Add yourself where you want to
  approve before it goes on. After two refusals the work calls you.
- **A work** opens on the same page as a session: the chat, what stands now, the files, and where it is on its workflow.
- Works go one at a time, after your sessions. Choose up to 8 at a time beside "Pause all": the plans of your sessions and
  the works of the factory share these places, your sessions first. With one local model they share its speed. Two works
  can be on the same project, each in its own copy: when both changed a file, the second one waits for you.
- Your files do not change until you accept. The one exception for the factory is a right you give: an agent alone, with a proof
  command that passes, may commit by itself. A workflow never does.
- An agent does not wake up again while a work of its own waits for you, and pauses after two failures in a row.
- A work keeps the team and the workflow it started with: changing them never disturbs it.

## Commits

- Only the selected files are committed, on the branch shown on the card. What you had staged stays staged. Nothing
  is ever pushed.
- The proposal is written at the end of a planned work. In a talk, "Write it for me" asks for it.
- "Auto-approve commits" commits a finished work by itself, only when its proof passed. It is refused in a repository
  with git hooks: they would run what the agent wrote, outside of the sandbox, before you read it. When you confirm a
  commit yourself, your hooks run.

## Keys

When you are not writing. A key that changes something only selects its button: `Enter` confirms.

| Key | Does |
|---|---|
| `j` `k`, arrows | Next and previous item |
| `↓` `↑` in the preview | Next and previous file, in the order of the list. A page of the agent that you clicked in keeps its keys |
| `Delete` in the preview | Delete the file you look at, after asking. The bin on a line of the list does it for any file |
| `Ctrl K` | From anywhere: goes to a session, by its name or a word said in it, or to a screen |
| `/`, `i` | Write in the line; `Esc` comes back to the keys |
| `y` | Picks the advised answer of every question left. Nothing goes before you submit |
| `Tab` | In an empty line, takes the next step the agent proposes, to change or send |
| `n` | New request, in the folder of the open session |
| `q` | Quick note: a task for later, in the project of the open session. `Alt Q` while you write |
| `r` `p` `f` `t` `w` `l` | Parts of the session: what stands now, preview, files, tasks, workflow, log |
| `v` | Split view: the preview beside the chat |
| `Ctrl` click on a session | Opens it beside the one you are in. Its button in the list does it too, or drag it to the left or the right half |
| `o` `u` | With two sessions: goes to the other side, closes the side you are in. The other keys act where you are |
| `g` `a` `c` `s` `h` | Go or Start, Put in my folder, Commit, Stop, Hand over |
| `1` `2` `3` | A ready answer |
| `d` | Discard, which asks first |
| `?` | All these keys |

## Limits to know

- Web searches go through Exa, which receives the search terms. The agent is told to keep your files, names
  and secrets out of them, but nothing enforces it.
- A command you allow has all your rights, and nothing takes back what it did: read it first. The agent waits
  15 minutes for your word, and a command stops after 10 minutes.
- The network is open inside the sandbox, including the services on this machine. Fennec itself asks for its key.
- Only folders up to 1 GB can be opened, inside your home and, under WSL, on the disks of Windows mounted as `/mnt/c`,
  `/mnt/d`… Files whose name looks like a secret, and heavy folders such as `node_modules`, are not copied: the agent
  does not see them. Nor are files over 100 MB, which do not count in that size: the agent is told their names. Going
  back to a message leaves the ones it made as they are.
- On a disk of Windows, reading and copying a folder is much slower than in Linux. Git runs in Linux there: when the one
  of Windows turned the ends of lines into CRLF, yours sees every file as changed, and no commit is made over changes of
  your own. `git config --global core.autocrlf true` in Linux makes both agree.
- A result with no command to prove it is judged by the same model, in a separate session. It can be wrong.
- The pages it makes are kept away from the tool, not from the internet.
- An app that needs a server is started by the `preview.sh` the agent writes, in the sandbox, on a throwaway copy.
  One app runs at a time.

## Code

| Folder | Holds |
|---|---|
| `core/` | The rules, without any input or output: conversation, plan, report, changes, prompts, and what the page shows |
| `engine/` | The agent engine: the loop with the model, its tools, the session it keeps. Run in the sandbox for one turn |
| `server/` | What touches the world: sandbox, models, copies, git, previews, figures, HTTP |
| `web/` | The page, in React. It draws what the server decides, nothing more |

`server/assets/look.js` is the one script outside of the page: Playwright, which lets the agent see its pages, is
driven in JavaScript. The API is in [CONTRACT.md](CONTRACT.md).

`just trial 3 bug page` tries the engine on known tasks with the model that is loaded, and counts the checks passed, the
time and the tokens. Without arguments, every task is done once.

Machine, in the bar on the left, shows the figures: CPU, memory and GPU of Fennec and of its engine, and where the time
goes. The machine is only read while someone looks or while an agent works.

[SECURITY.md](SECURITY.md) says what is protected and what is not, [CONTRIBUTING.md](CONTRIBUTING.md) how to take part.
