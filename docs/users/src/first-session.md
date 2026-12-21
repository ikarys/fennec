# Make your first change

fennec plans, writes the tests, builds and checks. You decide at each gate. Nothing lands on your branch without your click. This page takes about five minutes.

**Before you start**, have these at hand:

- A connected model: [connect a model](connect-model.md).
- An open project: [open a project](open-project.md).

> **From the terminal:** `fennec run --workflow plan-build-verify "<task>"` runs the same steps in your shell and asks the gates there; integration stays in the browser. See [command line](cli.md#run-a-workflow).

## Step 1: ask for the change

Click **New session**.

Type the request in the message box ①.

Use this example: `Add an add_todo(title) function to src/main.py that stores the to-do in an in-memory list, and make list_todos return that list.`

② is the mode. A new session starts on **Direct**, which works straight in your folder with no plan. Click it and pick **Plan** (plan, build, verify): this page follows that workflow. **Ask** answers about the project and changes nothing; **Build** builds a small change without a plan. A chat (**New chat** in the top bar) has no project and no branch.

③ shows the model that will answer. Click it to choose another.

Press Enter.

![A new session: the message box, the workflow and the model](images/first-session-1.png)

## Step 2: approve the plan

After a few seconds the plan appears: its steps, then **Done when** ①, the criteria that say the work is finished (C1, C2…).

Under them, **Checked before the work** runs each criterion's check before any work. **fails before the work** is expected: it proves the check really tests the change. It is marked **verified**: fennec ran it, no model judged it.

The question **Go with this plan?** waits for you.

Optional: type a remark in **Comment** ②.

Click **Revise** ③ to send the plan back with your comment, or **Go** ④ to start.

![The plan, its Done when criteria and the Go button](images/first-session-2.png)

## Step 3: the tests, usually nothing to do

The agent writes the tests first ①. It writes them before any code. The left rail shows where the run is.

fennec then runs every criterion's check. When each one runs a test that fails before the work, the tests are validated without you: the step **Validate the tests** shows **Validate** ② and the run goes on. Its **Details** say **Validated by fennec** and list the checks it ran.

Otherwise fennec stops and says why, for example **C2 has no check** or **C1's check passes before the work**. Read the list. Each test says which criterion it covers. **Not covered by a test** lists what is left uncovered. Not happy with them? Type a comment and click **Rework**. Otherwise click **Validate**.

Either way, the validated tests are protected. The builder cannot change them without asking you. It asks for a waiver that you grant or refuse.

To read the tests every time, turn on **Always validate the tests** in Settings > Workflows.

![The tests step, validated by fennec](images/first-session-3.png)

## Step 4: wait for the run to finish

The agent builds. Then fennec runs the criteria checks itself. Then two agents verify and review.

The rail ① shows each step. It shows **Finished 9/9** when done.

The card at the end sums up time, model calls, tokens, modified files and criteria: **verified** means checked by fennec, **indicative** judged by a model.

The work sits in its own worktree. It is not on your branch.

**Try it** runs the change in that worktree first. It is optional.

Click **Review and integrate…** ②.

![The run finished, the work is ready](images/first-session-4.png)

## Step 5: integrate

The dialog shows the commits, the files, the criteria and the security scanners.

The commit message ① is proposed by the model. It is marked indicative. Read its first line; click it to change it.

It becomes one commit, in your name, on your branch.

A **To accept** box ② appears when something needs your eye. It can be a file no plan step names. Read it: the button then says **Integrate and accept the point above**, so the click is your acceptance.

Want to understand the change first? The eye icon (**Narrate**) opens an agent that walks you through it, the speech bubble (**Understand**) one that answers your questions.

Read, then click **Integrate** ③.

![Integrate into main: commit message, accept, Integrate](images/first-session-5.png)

## Step 6: check

**Integrated** ① gives the commit (HEAD).

The change is on your branch. The agent's workspace is removed.

Close the dialog.

![Integrated: the commit landed on your branch](images/first-session-6.png)

## If something goes wrong

- The plan does not suit you. Click **Revise**. Add a comment.
- A step fails. The run stops and says why. Ask again in the message box.
- You do not want the work. Delete the session from the session list. Your branch never changed.

Done. Next: [use fennec from another machine](remote-access.md), or see [projects and sessions](sessions.md).
