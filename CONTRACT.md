# API of Fennec

One backend, several interfaces. The backend owns every state and every rule: an interface draws what it receives and
calls this API. The web page is the first one; a terminal can come later and needs nothing more.

JSON in and out. A refusal is `{"error": str}` with a 4xx status, in words made to be shown. The shapes are the
types of `core/src/view/` and, seen from the client, `web/src/api/types.ts`.

| Call | Effect |
|---|---|
| `GET /api/conversations?project=KEY` | The queue: projects, groups in the order to read them, a summary, what runs. Without `project`, all of it |
| `POST /api/conversations {"source"}` | New conversation in a folder, "" for none. The folder is copied |
| `GET /api/conversations/ID` | All its page shows: where it stands, the questions, the sheet, the log, the files that wait, what the line can do, the pages made |
| `POST …/ID/messages {"text"}` | Says something. While it works: a note for the next task. When it is blocked: the answer, and the work resumes |
| `POST …/ID/handoff {}` | "I leave you to it": the agent prepares the plan |
| `POST …/ID/answers {"answers": [str]}` | Answers to its questions, in their order: the ones of the talk become a message, the ones of the plan go into it |
| `POST …/ID/start {}` | Approves the plan |
| `POST …/ID/cancel {}` | Drops the questions of the talk, else the plan |
| `POST …/ID/stop {}` | Stops what runs. The files made so far still wait for a decision |
| `POST …/ID/proposal {}` | Has the analysis and the commit message written |
| `POST …/ID/settings {"auto_commit": bool}` | Commits a proved work without asking |
| `POST …/ID/accept {"paths"?, "commit"?: {"message", "branch"}}` | Puts the files in the folder, all of them without `paths`, and commits them when asked. Returns `{applied, conflicts, commit, commit_error, left_out, said}`. A refused commit leaves the files in place. `branch` is the one the user saw: the commit is refused when it changed |
| `POST …/ID/discard {}` | Drops the changes |
| `GET …/ID/diff?path=P` | `{"diff"}`: what changed in a file |
| `GET …/ID/text?path=P` | A Markdown file in passages: same, new, gone |
| `GET /api/folders?path=P` | Folders to pick from, inside the home |
| `GET /api/status` | The model: the one asked for, the ones served, its context, whether it answers |
| `GET /api/profile` | CPU, memory and GPU over the last ten minutes, and where the time goes |
| `POST /api/wake {}` | The user is there: wakes the model up |
| `GET /api/events` | Server-sent events, one at each change: `{"id"?, "call"?: {"title", "body"}}`. `call` when the user is wanted |

## Addresses of what the agent made

`http://<ID without c_>.localhost:<port>/<path>` serves the files of the private copy, and
`http://app-<ID without c_>.localhost:<port>/` passes everything, WebSockets included, to the app its `preview.sh`
starts. Until the app answers, and once it has stopped, a 503 page says so. These addresses cannot use the API.
