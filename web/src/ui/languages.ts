import hljs from "highlight.js/lib/core";
import type { LanguageFn } from "highlight.js";
import bash from "highlight.js/lib/languages/bash";
import cpp from "highlight.js/lib/languages/cpp";
import css from "highlight.js/lib/languages/css";
import diff from "highlight.js/lib/languages/diff";
import dockerfile from "highlight.js/lib/languages/dockerfile";
import ini from "highlight.js/lib/languages/ini";
import javascript from "highlight.js/lib/languages/javascript";
import json from "highlight.js/lib/languages/json";
import php from "highlight.js/lib/languages/php";
import powershell from "highlight.js/lib/languages/powershell";
import python from "highlight.js/lib/languages/python";
import rust from "highlight.js/lib/languages/rust";
import sql from "highlight.js/lib/languages/sql";
import typescript from "highlight.js/lib/languages/typescript";
import xml from "highlight.js/lib/languages/xml";
import yaml from "highlight.js/lib/languages/yaml";

/** Words of bash that start no command. */
const WORDS = "if|then|elif|else|fi|for|while|until|in|do|done|case|esac|function|select|time";

/** Bash, where any command shows, not only the ones of the shell, and what it is told with a dash. */
const commands: LanguageFn = (all) => {
  const shell = bash(all);
  const command = {
    scope: "title",
    begin: new RegExp(String.raw`(?<=^\s*|[;|&(]\s*|\b(?:sudo|then|do|else)\s+)(?!(?:${WORDS})\b)[\w./~+-]+(?=$|[\s;|&)])`),
  };
  const option = { scope: "attr", begin: /(?<=\s)--?[A-Za-z][\w-]*/ };
  return { ...shell, aliases: ["sh", "zsh", "shell", "console", "shellsession"], contains: [command, option, ...shell.contains] };
};

const LANGUAGES: Record<string, LanguageFn> = {
  bash: commands, cpp, css, diff, dockerfile, ini, javascript, json, php, powershell, python, rust, sql, typescript, xml, yaml,
};
for (const [name, language] of Object.entries(LANGUAGES)) hljs.registerLanguage(name, language);

/** The code in HTML, every character of it escaped, with its words named by what they are. `null` for another language. */
export function coloured(text: string, language: string): string | null {
  return hljs.getLanguage(language) === undefined ? null : hljs.highlight(text, { language, ignoreIllegals: true }).value;
}
