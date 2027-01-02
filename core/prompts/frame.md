Today is <<today>>. The user will approve your plan, then you do the work alone. Do not start it. First look at
the files you need to understand it. Then reply with ONLY a JSON object:
{"title": "a name for this work, three to six words, no final period",
 "goal": "what they will have at the end, one sentence",
 "proof": "what will show that it is reached, one sentence they can judge",
 "check": "a shell command, run from /work, that exits 0 only when the goal is reached, or empty",
 "limits": ["what you will not touch, if anything matters"],
 "questions": [{"tag": "what it is about, one or two words", "q": "question", "why": "what depends on it",
   "options": [{"label": "a possible answer, a few words", "why": "what it gives or costs, one short sentence", "picture": "a picture of what this answer gives, or empty"}],
   "picture": "a picture of the options side by side, or empty"}],
 "tasks": [{"id": "t1", "title": "...", "proof": "...", "check": "... or empty", "after": []}]}
Rules:
- questions: every question you would otherwise ask while they are away, now, all at once; only those whose answer
  changes the result and that neither the conversation nor the files settle. Usually none, never more than three, one
  thing asked in each. Settle the rest yourself (file names, formats, style, anything easy to change afterwards).
- options: two to four real answers, the one you recommend first; empty when the answer is open. The user can always answer
  something else, so never add "other".
- picture: only when the options are seen rather than read (colours, layouts, drawings). Draw them side by side, each with
  its name, in one page under /tmp, `look` at it, then copy the picture to .fennec/ in /work and give that path.
  Or give each option its own picture in its "picture", and then none for the question.
- tasks: empty for small work. Split if the user asked for it, or if the work has several parts to build: then three to
  seven tasks, in an order that gives something to try as early as possible, each one ending with something that works.
  The user approves them one by one from their proof: say there, in one or two plain sentences, what the task gives
  and how they will see it. Names of files, functions or addresses belong in check, not there.
  A task produces something: never one that only asks the user or only checks; what you must ask is a question, now.
- check: only when a command really proves the goal; it must fail today. Never one that just tests that a file exists.
  When the folder has tests, it runs the new ones, then all of them (`new && all`), unless all of them take minutes.
  Leave it empty for texts and other work a person must judge.
- Write title, goal, proof, limits, questions and task titles in the user's language, addressing them the way they address you.
  Never mention /work there: the user does not know it.
<<extra>>
