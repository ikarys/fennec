# Projects and sessions

A session is a conversation with an agent on one project; fennec keeps every session, its thread and its work. This page opens one, talks to the agent and reads what the session shows.

## Step 1: open the project's sessions

1. On the home page, open the **Projects** tab.
2. Click your project.
3. Click **Sessions** ① under **Work** in its left menu.

![A project's Sessions tab: the list and New session](images/sessions-1.png)

Each row ② shows the title, the agent (here **builder**), the status (here **Complete**) and when it last changed; the eye opens it, the bin deletes it. **Select several** deletes several at once.

Click a row to reopen a session, or click **New session** ③ to start one.

## Step 2: pick an agent and send a message

![Inside a session: thread, composer, context rail](images/sessions-2.png)

1. In the composer ② at the bottom, the mode button (**Mode: Direct** in a new session) lists under **Agents** **Direct** (works straight in your folder on what you ask: code, debug, configure, analyse, with no plan and no steps) and **Ask** (answers about the project with sources, changes nothing); under **Workflows** **Plan** (the **Plan, build, verify** workflow), **Build** (a small change built and checked without a plan) and the project's other workflows; and in the folded **Expert** group the other agents and **No workflow** (talk to the agent directly); see [workflows](workflows.md).
2. Optional: change the model next to it; **⋯** holds **Step by step** (the workflow stops before each step and waits for you; offered when a workflow is chosen), the reasoning effort (**auto**) and the MCP tools.
3. Type your message: `@` points to a file, `/` opens commands and skills.
4. Press `Enter` to send, or press `Shift+Enter` to add a line.

The thread ① shows the agent's messages, its tool calls and their results, with tokens and speed under each answer. While a turn runs, what you type is queued and reaches the agent between two tool calls. **Stop** stops the turn.

## Step 3: answer when the agent asks

When the agent asks a question, needs an approval or a plan decision, a decision bar appears above the composer. Click **Yes** or **No**, or type a free answer. The session shows **Waiting for you** on the home page under **Your turn** until you answer.

## Step 4: read the context rail

The rail on the right ③ has tabs: **Work** (where the work lands, the acceptance criteria, the modified files with a link to **Changes**), **Servers** (start the project's servers to try the change), **Canvas** (diagrams and drafts the agent wrote) and **Session** (tokens, cost, decisions, skills). A tab opens a drawer; the pin keeps it docked beside the thread; `Esc` closes it. **verified** marks what fennec computed itself; **indicative** marks what a model produced.

A workflow session also shows the **Run** rail on the left: the workflow's steps, their status and duration.

## If something goes wrong

- **Send** does nothing: a decision is pending above the composer; answer it first.
- The agent goes off track: press **Stop** and type what to do instead.
- The context gauge in the session header is nearly full: type `/compact` or click **Compact** next to the gauge.
- A session cannot be deleted: it is still running; stop it first.

---

## Reference

### Projects and sessions

The home page shows what needs you, then one list in tabs: **Overview** (recent sessions, favorite projects, this week's usage), **Projects**, **Chats** and **Night queue**. Use **New chat** to start a conversation without a project, folder, or git. A chat can switch agents like a session; workflows stay hidden because they need a project.

Open a project from the home page, under **Overview** or the **Projects** tab. The project page shows **Recent sessions** and **All sessions**, and offers **New session in this project**. The session list shows the title, status, modified time, and agent. A session with unintegrated work shows **to integrate**.

Session titles appear in the top bar tabs and the project session list. The top bar keeps open session tabs. You can close a tab, use split view, and open the command palette to search a session, project, page, command, or skill. Themes and display options are on **Settings** > **Appearance**.

Session states include **Running**, **Complete**, **Stopped**, **Error**, **Truncated**, **Idle**, **Waiting for you**, **Awaiting your decision**, **Paused**, **Interrupted**, **Workflow running**, **Workflow finished**, **Workflow blocked**, **Workflow stopped**, **Workflow errored**, and **Awaiting your answer**.

### Agents and modes

An agent is a session mode: its method and the tools it may use. fennec provides embedded agents, you can add yours in `~/.agents/agents`, and a project can define agents in `.agents/agents`.

The composer's mode menu offers four main choices: **Direct** (the Direct agent, with no workflow: what a new session starts on), **Ask** (the Question agent), **Plan** (the Plan agent inside **Plan, build, verify**) and **Build** (the Builder inside **Quick build**). **Expert** lists every other agent and workflow. A workflow starts only when you pick one.

| Agent | Use | Access |
| --- | --- | --- |
| Direct | Work on what you ask, in your folder: code, debugging, infrastructure, configuration, documentation, analysis | Write allowed |
| Plan | Explore the codebase and frame a plan | Read-only |
| Builder | Implement the task and verify it | Write allowed |
| Question | Answer a project question with sources | Read-only |

Switch the session agent from the composer's mode button, under **Expert** for the agents that are not one of the four main choices. You can also change the model and the **Reasoning effort** for a session from the composer; **⋯** holds the **Reasoning effort** picker. It offers **Auto (no effort)** and the efforts the session's model accepts. The choice wins over the agent's and the model's effort; a choice the current model does not accept falls back to auto. Changing it can make a local server re-read the whole context. Agents marked **Subagent** run only inside workflow nodes and are not offered as free session modes.

See [extending](extending.md) for writing your own agents.

### The composer

The composer is the **Message** input at the bottom of the session. Its placeholder is **Ask something… (@ for a file, / for a command)**.

- `Enter` sends; `Shift+Enter` adds a new line.
- `@` references a file.
- `/` opens commands and skills.
- **Attach an image** adds an image; you can also paste with `Ctrl+V` or drop a file. fennec accepts up to 10 files and 10 images, each at most 5 MB.

While a turn runs, a typed message is queued. Queued messages appear above the composer with **Queued** and **Remove from the queue**. fennec drops queued messages into the running turn between tool rounds. A slash command waits. The first queued message left starts the next turn when the current one ends. **Stop** clears the queue. A pending approval, waiver, or unfinished workflow run holds the queue until it is resolved.

**Stop** stops the turn and clears the queue. **Pause** asks a running workflow to stop after the current step. Open tool calls are closed after a stop or crash.

Slash commands include:

```text
/compact
/<skill>
```

A message that starts with `!` runs the rest as a shell command on your machine, in the session's folder, without the model and outside the sandbox: `!git status`, `!ls`. Before you send, the composer switches to shell mode: a yellow "Shell" band says where the command runs, the text turns monospace and the send button shows a terminal. In a new session the band says to send a first message instead. The command, its output and its exit code appear on your side of the thread, and the model reads them on its next turn. A command runs at most 2 minutes, has no terminal (interactive programs do not work), and waits for the end of a turn or an answer to a pending question.

`/compact` summarizes the conversation to free context. `/<skill>` loads a skill. Skills are `SKILL.md` packages from `~/.agents/skills` and the project's `.agents/skills`. Always-active skills are set on **Settings** > **Skills**.

### Questions and approvals

The pending plan and anything that blocks the agent appear in a decision bar above the composer.

When the agent asks a question, the turn ends and the answer is the next input. The question appears in the decision bar and shows **Question**, **Yes**, **No**, and **Or answer freely in the input area.**

Rule approvals and waiver requests also pause the turn. You answer in the decision bar. A waiver grants a protected file for 1, 8, or 24 hours in that session and writes an ADR to the session's `docs/adr/`. See [rules](rules.md) and [the review gate](review-gate.md#waivers). A command that would run outside the sandbox always asks; see [the sandbox](sandbox.md#commands-outside-the-sandbox).

### Undoing an edit

In a session working in place, without a worktree, each `write_file` and `edit_file` card has an undo button. It asks for confirmation, then puts the file back as it was before that call, or deletes it if the call created it; any later change to that file is lost. The card then shows **undone**. Each edit can be undone once, never while a turn runs.

A file changed by a shell command has no undo, nor does a file over 10 MiB (its card says it cannot be undone). In a worktree session, the branch is the undo: you integrate or not.

### Delegated child sessions

With **Allow delegation** on in **Settings** > **Agents & delegation**, the plan, builder, and question agents can hand a self-contained task to a read-only agent in a hidden child session. The parent waits and receives only the child's final answer. The tool card shows the agent and task, marks the answer **indicative**, and shows the time the child ran. A child cannot delegate further. Only top-level web turns delegate.

### Compaction and context

Automatic compaction runs when the context reaches the threshold set by **Compact at (%)** in **Settings** > **Providers**. `0` disables automatic compaction. You can also type `/compact`.

Compaction opens a new window from the model's summary plus facts taken from the log, such as files changed and the last request. The log keeps everything.

The **Session** tab has a **Model context** section that shows **Session tokens**, **Calls**, **Estimated cost**, **Last call**, and **Composition**. Clicking the context gauge opens the **Session** tab on that section. The session header's context gauge has **Compact** to compact manually.

### Replaying a message

You can replay a typed message. fennec sends it again and keeps the log append-only.

### The context rail

The right-hand context rail shows what the model sees and what fennec computed. It has tabs: **Work**, **Servers**, **Session**, and **Canvas**. A plugin can add a **Plugins** tab or a tab of its own. The **Work**, **Servers**, and **Session** tabs show a live status. A tab opens a floating drawer; the pin docks it as a column beside the thread; **Close (Esc)** or the tab closes it.

fennec marks items **verified** when it computed them deterministically and **indicative** when a model produced them.

- **Work** shows **Where the work lands**, **Criteria**, the five most changed files with a link to **Changes**, and buttons to open a terminal and the IDE in the worktree.
- **Servers** starts the project's servers in the worktree. **Try it** opens it from the worktree row, the integration decision, or the last run's end card.
- **Session** shows cost and tokens (**New input** and **Cached input**, each with its share of the cost), then **Decisions**, **Skills**, **Vision**, and **Plugins**. Its **Model context** section shows the context breakdown.
- **Canvas** lists the session's canvases; click one to open it. A canvas the agent writes opens itself and reveals the tab.

### Session workspace and changes

When a session uses a worktree, it works in a git worktree on a `fennec/…` branch. Your checkout is not written until you integrate.

The **Changes** page lists the branch's files in review order, shows the selected file's diff against the session's base, and can open the whole file in the IDE chosen in **Settings** > **Appearance**. Diffs are cut at 5,000 lines.

The **Work** tab's buttons open your terminal, IDE, or file explorer in the worktree. These tools run outside the sandbox with your environment. See [the sandbox](sandbox.md).

### Deleting sessions

From the project page, use **Delete the session**. A running session cannot be deleted. If a session has unintegrated work, fennec warns that its commits will be lost. Deletion removes the thread, workflow steps, agent workspace, and git branch. Usage figures remain in **Insight**. The action is permanent.

## Where to go next

- [Plans](plans.md)
- [Workflows](workflows.md)
- [The review gate](review-gate.md)
- [Tasks](tasks.md)
- [Understanding](understanding.md)
- [Settings](settings.md)
- [CLI](cli.md)
