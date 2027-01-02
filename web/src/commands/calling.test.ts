import { expect, test } from "vitest";
import { calling } from "./calling";

/** What is asked for a line whose caret is at the `|`. */
const at = (line: string) => calling(line.replace("|", ""), line.indexOf("|"));
/** The same line once this is picked, the caret shown. */
const picked = (line: string, word: string) => {
  const { text, caret } = at(line)!.put(word);
  return `${text.slice(0, caret)}|${text.slice(caret)}`;
};

test("a command and a place are called from the start of the line, a file from anywhere", () => {
  expect(at("/fi|")?.typed).toBe("/fi");
  expect(at("/model qw|")?.typed).toBe("/model qw");
  expect(at("#ta|")?.typed).toBe("#ta");
  expect(at("!ls -a|")?.typed).toBe("!ls -a");
  expect(at("!cat @re|")?.typed).toBe("@re");
  expect(at("look at @src/a|")?.typed).toBe("@src/a");
  expect(at("/fix (@a|)")?.typed).toBe("@a");
  expect(at("one\n@|")?.typed).toBe("@");
});

test("words, addresses and what is after the caret call nothing", () => {
  for (const line of ["|", "fix|", "a /fix|", "a #task|", "done!|", "![a](b.png)|", "me@home.org|", "@a then|", "|@a", "|/fix"]) expect(at(line), line).toBeNull();
});

test("what is picked takes the place of the word, and the rest of the line stays", () => {
  expect(picked("/fi|", "/fix ")).toBe("/fix |");
  expect(picked("see @re| and go", "README.md ")).toBe("see README.md |and go");
  expect(picked("see @re|ad\nand go", "README.md ")).toBe("see README.md |and go");
});
