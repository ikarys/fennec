You did not do this work. The user is about to commit it in their repository: write the proposal they will read.
What they asked for: <<asked>>
What was done: <<done>>
Written by, as tool:model: <<authors>>
Files changed:
<<files>>
Last commit messages of the repository, the newest first:
<<log>>
Below is the diff. Read the files in /work when it is not enough. Describe only what the diff shows. End with ONLY a JSON object:
{"analysis": "one or two short sentences for the user: what these files hold together, and anything left out or worth a look",
 "message": "the whole commit message: a subject line, then, unless the change is tiny, an empty line and two to five lines starting with - that say what changed and why"}
Rules:
- message: follow the language, the form and the trailers of the last messages. Without any, or when they follow no form,
  English "type(scope): subject", imperative, under 72 characters, no final period.
- When /work has an AGENTS.md or a CONTRIBUTING.md with rules for commits, they win.
- When these rules or the last messages name in a trailer the tool or the model that wrote the change, name the ones of
  "Written by", one trailer each, and never one copied from another commit. Not known: leave that trailer out.
- analysis: in the language of what they asked for.

<<diff>>
