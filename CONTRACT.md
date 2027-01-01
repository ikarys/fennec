# API of Fennec

One backend, several interfaces. The backend owns every state and every rule: an interface draws what it receives and
calls this API. The web page is the first one; a terminal can come later and needs nothing more.

Every call gives the key of the page, in `x-fennec-key` or, where no header can be set, as `?key=`. Without it: 401.

JSON in and out. A refusal is `{"error": str}` with a 4xx status, in words made to be shown. The shapes are the
types of `core/src/view/` and, seen from the client, `web/src/api/types.ts`.

| Call | Effect |
|---|---|
| `GET /api/conversations?find=WORDS&only=you` | `only` is `you`, `working` or `archived`. A session that was put away is only there with `archived` or when something is looked for. Each one has its `care`: whether it is `archived`, why it is `held` ("" when it can be put away or deleted) and the `loss` when it is deleted. Every session under its project, in the groups the user made. A project has a `mark`, always the same one: `sign`, a drawing of the page, and `hue`, one of `teal`, `pink`, `violet` and `blue`. In a project, the ones `under` a session, one level only, come with what it `holds`. `find` keeps the ones that have these words in their title, project or group, or in one message, which `found` then shows: its time `at`, the `word`, what comes `before` and `after`. It reads days too, on which something was said: `today`, `yesterday`, `28/12`, `28/12/2026`, `2026-12-28`; `only` is `you` or `working`. `serving` is the session whose app runs, `works` how many works of the factory wait for the user |
| `POST /api/conversations {"source", "group"?, "text"?, "filing"?, "agent"?}` | New conversation in a folder, "" for none, in a group of its project when given. `agent` is as in its settings. The folder is copied. With the first message as `text`, nothing is made when it could not be said; it is sent after, on its own. `filing` is as in its settings, and counts from the first answer; without it, the session follows the choice of its folder |
| `GET /api/hosts?chosen=ID` | Who there is to talk to: `ready`, the session's own agent (its `id` is "") and those that come with Fennec, then the `team` of the user, without those that have no mission. Each one has its `id`, `name`, `face`, `hue`, what it is `about`, the `model` it brings ("" for the one of the session), and `on` for the chosen one |
| `GET /api/filing?folder=PATH&chosen=session` | Before a session exists: who can put its files in this folder, the one that would count marked. Nothing without a folder |
| `GET /api/conversations/ID` | All its page shows: where it stands, its `tabs` and the one in `front`, the questions, the sheet, the log, the last `reply` when it is worth a line, the files that wait (`approval`: `asks` when it is put before the user now, `brief` when one line is enough; `can_always` when those of the session can be accepted once and for all), what the line can do and the `next` message it offers, the pages made, the agents, models and efforts to pick from (`brain`: `told` says what is chosen in one line, each of its `agents` has for `value` the model it starts with, and `models` holds those of the one picked; `null` for a work of the factory), where its `app` stands, the instructions of the project its agent follows (`guide`: `{"path", "note"}`, `null` for none), what it is `prepared` from while it waits to be started, the last session it prepared that waits (`beside`), the session it is under (`above`, "" for none) and the `heads` it can be under, how full its model is (`context`: what it has `held`, its `level` in hundredths, `used` and `tight`, `null` when nobody knows how much it can hold, whether it `sums_up` now, and the `cost` since the start, with the share of what was read that the model server still had, when it says it; `null` before the first answer), who answers next (`host`, as in `/api/hosts`, `null` when nobody can be picked), and its `job` when the factory has it: who has it now, the workflow with how far it is, and what each one did |
| `POST …/ID/messages {"text", "files"?}` | Says something, with the files at these paths: one of the two is enough. Messages, those that wait and the `next` one list their files apart from their words, each `{"path", "name", "kind"}`, `kind` being `picture` or `file`. While it answers, the words wait in `composer.waiting`, each with `at` and `when` it is read: between two steps, or once the answer ends, as the next request. While a plan is written they correct it, once it is there. While it does a work: a note, in the log at once, read between two steps or with the next task. Who judges the work reads none. When it is blocked: the answer, and the work resumes. Words that start with the name of a command are replaced by its prompt for the model: the message keeps them in `text`, with `command` (`/fix`) and the `prompt` in pieces, the ones that were `typed` marked. A name alone that calls nothing is refused |
| `POST …/ID/files?name=NAME`, the bytes as `application/octet-stream` | Hands a file to the agent: it is kept in `.fennec/` of its copy under a safe name, numbered when one is there, and never offered as a change. Answers `{"path", "name", "kind"}`; the message that goes with it gives the path in its `files`. 25 MB at most; a name that says secrets is refused |
| `POST …/ID/unsay {"at"}` | Takes back words that wait, named by their time. Refused once the agent has read them. A message read while it worked has a `note` that says so, and only offers `copy` |
| `POST …/ID/hurry {"at"}` | Stops what runs to send words that wait, named by their time: they are the next request, the others still wait. Refused when nothing runs, once the agent has read them, and while a plan is written; `can_hurry` says so for each |
| `POST …/ID/replay {"at", "text"?, "files"?}` | Goes back to the request of a message and asks it again, or `text` with these `files` in its place. `at` is the time of the message: it names it. All that is below is dropped, and the agent's files are as they were then. Refused while it works |
| `POST …/ID/fork {"at"}` | A new session of the same group that holds all up to this message, files included. A request is left out and offered as `next`. Answers 201 with the new session. Each message lists in `offers` what can be done with it: `copy`, `keep` (make a command of it), `fork`, `edit`, `replay`, with a `warning` when something is lost: an answer is asked again from its request. A message that says what went wrong is `failed`, and offers `replay` when it left a request without an answer |
| `POST …/ID/handoff {"text"?, "files"?, "flow"?}` | "Big job", with a last word or none: the agent prepares the plan. With `flow`, a workflow of the factory, the plan is cut in the parts it is done for, 40 at most, and `crew` says who will take each step. What the user corrects keeps the workflow. Refused for a work of the factory: it has its steps |
| `POST …/ID/answers {"answers": [str]}` | Answers to its questions, in their order: the ones of the talk become a message, the ones of the plan go into it |
| `POST …/ID/start {}` | Approves the plan, or starts a prepared session. A plan written for a workflow goes to its team, which keeps its members and its steps as they are now. Also takes up again the work of a team that was stopped |
| `POST …/ID/verdict {"good": true}` or `{"redo": [{"part", "why"}]}` | What the user says of the result of a team, which `board` shows: the parts, each with the file that shows it, and what happens after. `good` keeps it: only then can its files go in the folder, and the agent of the session answers again. `redo` sends these parts back, each with what to change, "" for another version; the steps done once at the end run again, the other parts stay. Parts that do not exist are left out. Refused when none is left, and when no result waits |
| `POST …/ID/prepared {"request", "knows": [str]}` | Changes what a prepared session starts from |
| `POST …/ID/remove {}` | Deletes a session for good, with its copies. Refused while it is under way, and for a work of the factory |
| `POST …/ID/cancel {}` | Drops the questions of the talk, else the plan |
| `POST …/ID/stop {}` | Stops what runs. The files made so far still wait for a decision. The words it did not read are offered again as `next` |
| `POST …/ID/proposal {}` | Has the analysis and the commit message written |
| `POST …/ID/settings {"auto_commit"?: bool, "filing"?: "ask"\|"session"\|"always", "leave"?: "ask"\|"fenced", "group"?: str, "under"?: str, "title"?: str, "archived"?: bool, "model"?: str, "effort"?: str, "agent"?: str}` | `agent` picks who answers from the next message on, "" for the session's own (refused while a work is under way, and for a work of the factory). Names the session, for good; puts it away or takes it back (refused while it is under way; something said later takes it back too). Commits a proved work without asking (refused for a work of the factory, unless its agent works alone and may commit; `approval.auto_commit` is then `null`); says who puts its files in its folder: the user, or Fennec after each answer, in this session or in all those of the folder; what waits goes at once (refused without a folder, and for a work of the factory; the choices are in `filing`, empty then); says who gives the word for its commands on the machine: the user, each time (`ask`, which forgets all they allowed), or nobody for those that run behind the fence (`fenced`; the choices are in `leave`, empty while it is the user; refused for a work of the factory); moves the session to a group of its project, "" for none, or `under` another session of its project, which is under none itself (refused for one that has others under it); picks the model and the effort from the next message on, which the next new session takes too (refused for a work of the factory: each agent has its own) |
| `POST …/ID/accept {"paths"?, "commit"?: {"message", "branch"}}` | Puts the files in the folder, all of them without `paths`, and commits them when asked. Returns `{applied, conflicts, commit, commit_error, left_out, said}`. When git refuses the commit, `commit_error` says why and nothing moves: the files still wait, with what the checks of the user wrote in them. `branch` is the one the user saw: the commit is refused when it changed. Refused in a session without a folder: its files are only shown |
| `POST …/ID/discard {}` | Drops the changes |
| `POST …/ID/delete {"path"}` | Deletes a file of the preview from the copy of the agent. One that the user has too becomes a change that waits for their word. 404 for what is not in `pages`, and for the app. Each page has its `loss`: what deleting it does, "" when it cannot be |
| `GET …/ID/steps/N` | What there is to see of a step: `{"title", "form": "plain" or "diff" or "output" or "thought", "text", "picture"?: {"mime", "data"}}`, the picture in base64. 64 KB of text at most: the middle of a longer one is hidden. A 404 once its message is gone |
| `GET …/ID/diff?path=P[&since=S]` | `{"diff", "since": [pick]}`: what changed in a file that waits, which counts as read from then on. `S` is `start` (all of it), `reading` (since what the user had read before) or `request` (since their last request); without it, or when it is not offered, `reading` if there is one, else `start`. `since` holds what is offered, nothing when there is no choice |
| `GET …/ID/text?path=P` | A Markdown file in passages: same, new, gone |
| `POST …/ID/reveal {"path"}` | Shows a file in the file explorer of the machine, the one of Windows under WSL: in the folder of the user when the same file is there, else in the copy of the agent |
| `GET …/ID/app` | `{"state": "off" or "running" or "stopped", "port", "output"}`: the server of its app, with the last lines it wrote |
| `POST …/ID/app {"do": "stop" or "restart"}` | Ends that server, or starts it again |
| `GET …/ID/context` | What fills its model: how much is `held` `of` what, the `rows`, the largest first, each with its `name`, `count`, `size`, `share`, the `width` of its bar in hundredths, and the `rows` it is made of; the `free` one is what is left. `blocked` is why it cannot be summed up now, "" when it can. The size of each part is an estimate; together they make what the server of the model counted. A 404 before the first answer |
| `POST …/ID/compact {}` | Has the conversation summed up, for its model only: the log stays whole, and gets a message that is `summed`. 409 with the reason while it works, right after a summary, or when it is too short |
| `POST …/ID/keep {"at", "offer", "keep": {"place", "text"} or null}` | What the user says of a fact the message said at `at` proposes, named by its text in `offer`: keeps it, in their words and where they want (`me`, `project` or a subject), or drops it. Each message lists them in `keeps`: `place`, its `label`, `text`, and whether it is `kept`. 409 when it is not there or kept already |
| `POST …/ID/errand {"number", "word"}` | What the user says of the command that waits in `live.asks`: `run` it, run it and allow the same one for the `session`, run it and allow all those without risk, which run behind the `fence`, `refuse` it, or run it in the `terminal`. 409 when it no longer waits, 400 for a word that is not offered |
| `POST …/ID/terminal {"text"}` | Runs a block of the chat in the terminal of the session, opened when there is none. 409 while something else runs there |
| `GET …/ID/terminal?key=` | A WebSocket on that terminal. Binary messages are what it shows and what is typed; the first one is what it shows already. The page sends its size as text, `{"cols", "rows"}`. It closes when the shell ends; the shell goes on when the page leaves |
| `POST /api/projects/place {"key", "beside", "after": bool}` | Puts a project before or after another one, whose pin it takes, or lack of one |
| `POST /api/projects/pin {"key", "on": bool}` | Keeps a project at the top, or no longer |
| `POST /api/projects/remove {"key"}` | Takes a project out of Fennec: deletes all its sessions, the archived ones too, its groups and its pin. The folder of the user is not touched. 409 while one of the sessions is under way: nothing goes. In the tree, `leaving` says why it is `held` and what the `loss` is |
| `POST /api/groups {"project", "name"}` | New group in a project. A name is unique there |
| `POST /api/groups/rename {"project", "name", "to"}` | Renames a group |
| `POST /api/groups/remove {"project", "name"}` | Removes a group. Its sessions stay, right under the project |
| `GET /api/commands?typed=T&id=ID` | What can be called for a line that starts with `/`, in a session or, with `folder=P` instead of `id`, in a new one. `picks`: each with its name in three parts (`before`, `word` for what was typed, `after`), `what` it does, where it comes `from`, and what picking it does in `act`: `{"do": "write", "text"}` puts this in the line, `{"do": "model", "model"}`, `{"do": "new"}`, `{"do": "compact"}`. `command`: the one whose name is written in full (`usage`, `what`, `path`, `text`), `null` for none. The skills of the agent are in the list too, `from` says so, and `text` is "" for one: calling it tells the agent to use it |
| `POST /api/commands {"id" or "folder", "name", "what", "text", "scope"}` | Writes a command in a new file, for the `project` or for the `user`. Answers 201 with how to `call` it. Refused when the name exists |
| `GET /api/folders?path=P` | Folders to pick from, inside the home |
| `GET /api/status?session=` | The model that answers in a session, "" for a new one: the one asked for, the ones served, its `context` and the number of tokens from which it gets `tight`, both `null` when its server does not say, whether it answers |
| `GET /api/mind` | The agents, models and efforts a new session can pick from, the ones it would take marked, and a `note` when the model has to be loaded first |
| `POST /api/mind {"model"?, "effort"?}` | Changes what a new session takes |
| `GET /api/settings/models` | The `servers`, in the order they are asked: `url`, `name`, how each is (`standing`, `trouble`), `has_key` (never the key), in `fixed` why it cannot be moved or removed, and its `models` that can be talked to: `id`, `label`, `standing`, `offered`, `added` by hand, what the user says of it (`named`, `tokens`) and what it `holds`. `agents`: the programs that are agents of their own, with their `id`, `name`, how each is in words (`standing`), its `models`, and `login`: `in` when the user has to log in, `out` when they can log out, "" when it is not installed. `public`: well-known servers to propose. The menu of the models that make pictures, `context` as the user says, in `usual_context` what counts when they do not, and what new sessions start with |
| `POST /api/settings/models {"do": …}` | One change: `add` a server (`name`, `at`, `way`), `change` it (`url`, `name`, `at`, `way`), `remove` it or `look` at its list again (`url`); `offer` a model (`url`, `id`, `on`), where `url` is the `id` of an agent for `look` and `offer`; `add_model` or `set_model` (`url`, `id`, `label`, `tokens`), `drop_model` (`url`, `id`); `pictures` (`id`), `context` (`tokens`), `apart` (`apart`). `way` is `{"by": "nothing"}` or `{"by": "key", "key"}`, where "" is the key that is kept. Gives the settings it leaves |
| `POST /relay/TICKET/v1/…` | For the agent, not for the page: passes `chat/completions`, `images/generations` or `images/edits` on to the server of its model, with the key. The ticket lasts one turn, then it is a 403 |
| `GET /api/settings/sessions` | What the sessions take on the disk: how many there are (`count`), how many are `archived`, their `size`, what else to know (`foot`), and the `rows`, the largest first: `id`, `title`, `project`, `updated`, `archived`, why it is `held` ("" when it can be put away or deleted), `size`, `why` it is large ("" when it is not), and the `width` of its bar in hundredths. A file that several sessions hold counts in each row, once in the sum. `said` is what the last change could not do, "" for nothing |
| `POST /api/settings/sessions {"do": "archive" or "remove", "ids"}` | Puts these sessions away, or deletes them for good. One that is under way stays, and `said` says so; the others go. Gives the same view |
| `POST /api/settings/sessions/toll {"ids"}` | Before that: the `count` of these sessions, the `size` that deleting them frees, and the `loss`. A file that another session holds too stays, and `loss` says so |
| `GET /api/settings/skills` | The skills by place, each with whether the agent is told of it |
| `POST /api/settings/skills {"name", "on"}` | Tells the agent of a skill, or no more. Gives the same list |
| `GET /api/settings/skill?project=&name=` | What a skill says |
| `GET /api/settings/memory` | What the user keeps between sessions: what it costs each one (`cost`), and the `sheets`, each with its `name`, `label`, `note`, what it is `about` (`null` when it is not a subject) and its `facts`: `id`, `text`, `at`, and the session it comes `from` when it is still there |
| `POST /api/settings/memory {"do": …}` | One change: `add` (`place`: `me`, a folder or a subject, `text`), `amend` (`id`, `text`), `move` (`id`, `place`), `forget` (`id`), `forget_sheet` (`name`), `describe` (`name`, `about`). Gives the same view |
| `POST /api/settings/memory/learn {"ids"}` | Starts a session that reads these ones, 10 at most, and proposes what to keep from them. Gives its `id` |
| `GET /api/settings/agents/ID/in/terminal?key=` | A WebSocket on a terminal where the user logs in to an agent, or out of it with `out` in the place of `in`. Like the one of a session, and it closes once that is done: `look` at the agent then. 404 when it is not installed |
| `GET /api/settings/mcp` | The MCP servers: where each one is, whether it is on, what its tools cost, why it cannot be used, and its tools with whether each is lent and `acts`, true when it does not say that it changes nothing. `login` is `needed`, `done`, or `none` when there is none to do. `form` is how it is set, for who changes it: `at`, `by`, the names of the headers or variables `kept`, `client`, `has_secret`, `scopes`. In `found`, the ones of Claude Code that are not here. Never a token |
| `POST /api/settings/mcp {"do": …}` | One change: `add` (`name`, `at`: an address or a command, `way`), `change` (`name`, `to`: its new name, `at`: as in `form` when it is the same, `way`: what is kept and left empty stays), `disconnect` (`name`: forgets its login), `import`, `remove` (`name`), `turn` (`name`, `on`), `tick` (`name`, `tool`, `on`), `look` (`name`: asks it again what it can do). Waits for the servers it is about, and gives the settings it leaves. `way` is what opens it: `{"by": "nothing"}`, `{"by": "key", "key"}`, `{"by": "headers", "headers": [{"name", "value"}]}` or `{"by": "login", "client", "secret", "scopes"}`, where all can be "" |
| `POST /api/settings/mcp/connect {"name", "origin"}` | Starts the login of the user to a server. Gives `{"page"}`, to open in the browser: it comes back to `origin`, the address of the page, which is on this machine. 502 says why there is no login, such as a server that wants a client ID |
| `POST /api/settings/mcp/finish {"address"}` | Ends it with the whole address the browser came back to, which serves once. Gives the settings |
| `GET /api/profile` | CPU, memory and GPU over the last ten minutes, and where the time goes |
| `POST /api/wake {}` | The user is there: wakes the model up |
| `GET /api/events` | Server-sent events, one at each change: `{"id"?, "call"?: {"title", "body"}, "live"?}`. Without `id`, everything may have changed. `call` when the user is wanted. With `live`, at most ten times a second, it is only what the agent does now: there is nothing to read again |

What the agent did for an answer is in its message: `work` (`null` when it only spoke) is `{"summary", "rows"}`, with how
long the answer took (`time`) and how fast the model wrote on average (`speed`), both "" when unknown. While it works,
the conversation has the same rows in `live`, as `{"rows", "line", "asks"}`: `line` says what happens now in a few words,
and `live` is `null` once the answer is in the log. `asks` is a command that waits for the user, else `null`: `number`,
`command`, `why`, `by_hand` when it wants a password and only goes to the terminal, `repeats` when it can be allowed for
the session, `fences` when all that is without risk can be allowed with it. A row is what it said (`words`) or a `step`, whose `id` asks for what
there is to see of it, `null` when nothing was kept.

## The factory

A work of the factory is a conversation with a `job`: every call on `/api/conversations/ID` works on it, but it is
not in the list of the sessions. A session that follows a workflow stays a session: only its steps are done by the team
of the factory. The shapes are in `web/src/api/factory-types.ts`.

| Call | Effect |
|---|---|
| `GET /api/factory?agent=ID&flow=ID&task=ID` | The whole screen: the team, the workflows, the `board`, what `give` offers. The board has a shelf per project, then what agents do on their own, then what is done; each line is a `task`, or a work without one (""), with where it stands and what it `can` do. With `agent` or `flow`, its page and its works in their `lots` instead of the board; with `task`, the page of that task. With `columns=true`, `kanban` in place of the board: the columns, each card saying which ones it can go `to`, narrowed to one `project` by its key |
| `POST /api/factory/halt {"on": bool}` | Pauses everything, or goes on. What runs ends its step first |
| `POST /api/factory/start-up {}` | Hires a ready team with two workflows. Refused when somebody is there |
| `GET /api/factory/launch` | What a session can be left to: the `flows` of the user, and the `ready` ones they can add, with who each of them hires |
| `POST /api/factory/ready {"id"}` | Adds a ready workflow, and hires who is missing. Returns its `{"id"}`. Refused when it is there |
| `POST /api/factory/agents {}` | New agent, at rest. Returns `{"id"}` |
| `POST …/agents/ID {"name"?, "role"?, "face"?, "mission"?, "done"?, "check"?, "wake"?, "projects"?, "limit"?, "write"?, "run"?, "commit"?, "model"?, "effort"?}` | Changes an agent. What is absent stays. `wake` is `work`, `commit`, `quarter`, `night` or `monday`; `limit` is in minutes; `model` is "" for the one already loaded, `effort` "" for its usual one |
| `POST …/agents/ID/on {"on": bool}` | Starts or pauses an agent. Refused without a mission and a way to know it is done |
| `POST …/agents/ID/run {}` | Has it do its mission now, in each of its projects |
| `POST …/agents/ID/remove {}` | Takes it out of the team and of the workflows. Its works go on |
| `POST /api/factory/flows {}` | New workflow. Returns `{"id"}` |
| `POST …/flows/ID {"do", …}` | One change, below. Returns the `{"id"}` of the step it added |
| `POST …/flows/ID/remove {}` | Removes a workflow. The works that follow it go on |
| `POST /api/factory/tasks {"project", "text", "to"?}` | Writes a task for a folder, "" for none: the first line is its title, the rest its note. With `to`, gives it right away; when that is refused, nothing is written. Returns `{"id", "work"}`, `work` being the conversation it started, "" for none |
| `POST …/tasks/split {"text"}` | What a text would add as a list, one task for each item: what the button says (`act`, "" when it is not a list), the `titles`, and what is `left` out. Writes nothing |
| `POST …/tasks/each {"project", "text"}` | Writes a task for each item of a list, for nobody yet, or none when one is refused. Ticked items are left out. 100 at most |
| `POST …/tasks/clear {"project"?}` | Puts what is done until now out of sight on the board, in the project with this key, "" for all. Nothing is removed: a task keeps its page, and a work the one of its agent |
| `POST …/tasks/ID {"title"?, "note"?, "project"?, "settled"?}` | Changes a task. What is absent stays. `settled` is a list of `{"q", "answer"}` written at the end of its note, without those that have no answer. Its project is refused while somebody is on it |
| `POST …/tasks/ID/refine {"wish"?}` | Has the model of new sessions make it ready for an agent, as `wish` says. It reads a copy of the project, runs nothing, and changes nothing. Returns `{"title", "note", "questions", "remark"}`: the note leads to files that exist and says when it is finished, `questions` are what the user has to settle, `remark` what to know before giving it, "" for nothing. Closing the request stops it. Refused once the task is done, 502 when no model gives an answer |
| `POST …/tasks/ID/give {"to"}` | Gives it to an agent, a workflow, or `session`: a new session starts with its words. Returns `{"id", "work"}`. Refused while its work is under way or waits for the user, and once it is done |
| `POST …/tasks/ID/done {"on": bool}` | Ticks it, or unticks it. A task is also ticked when all the files of its work are accepted; a session never ticks its own |
| `POST …/tasks/ID/drop {"column"}` | Drops it on a column of the board: `todo` takes it back, `done` ticks it, one of the user gives it to the first of its takers that is free. Only a column listed in the `to` of its card. Returns `{"id", "work"}` |
| `POST …/tasks/ID/remove {}` | Removes it. What it was given to goes on |
| `POST …/columns {"takers"}` | Adds a column to the board, for agents and workflows. Returns `{"id"}` |
| `POST …/columns/ID {"takers"}`, `…/columns/ID/remove {}` | Changes who takes what is dropped there, or removes it. Its cards show in the others |
| `POST …/works/ID/first {}` | Does it before the others that wait |
| `POST …/works/ID/remove {}` | Removes a work and its copy. Refused while it runs. Its task is to do again |

A change of a workflow, by its `do`:

| `do` | With | Effect |
|---|---|---|
| `rename` | `name` | Another name |
| `add` | `who`, `spot` | Adds a step. `spot.at` is `link` (`from`, `to`), `beside` (`from`, `x`, `y`), `after` (`id`), `free` (`x`, `y`) or `last` |
| `set` | `id`, `who`, `does` | Changes a step |
| `each` | `id`, `each` | Does a step once for each part of the plan, or once. Refused when a step done once would stand between two done for each |
| `frame` | `part`, `settle` | What one part is called ("chapter"), and what the plan settles with the user first |
| `move` | `steps: [{"id", "x", "y"}]` | Moves steps |
| `link` | `from`, `to` | Hands the work on. Only to a step listed in `onward` |
| `refuse` | `from`, `to` | Who gets back what a step refuses, "" for nobody. Only a step listed in `back` |
| `remove` | `steps`, `links` | Removes steps and links. What was before a step is linked to what was after |
| `tidy` | | Lines everything up |

`who` is the id of an agent, or `me` for the approval of the user. The two ends are `start` and `end`.

## Addresses of what the agent made

`http://<ID without c_>.localhost:<port>/<path>` serves the files of the private copy, and
`http://app-<ID without c_>.localhost:<port>/` passes everything, WebSockets included, to the app its `preview.sh`
starts. Until the app answers, and once it has stopped, a 503 page says so. These addresses cannot use the API.
