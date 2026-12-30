import { render } from "@testing-library/react";
import { expect, test } from "vitest";
import { Code } from "./Code";

/** The words of a kind in a code, and all that shows. */
function shown(text: string, language: string) {
  const { container } = render(<Code text={text} language={language} />);
  const words = (kind: string) => [...container.querySelectorAll(`.hljs-${kind}`)].map((word) => word.textContent);
  return { words, all: container.textContent, container };
}

test("a command shows what it runs, what it is told and what it is given", () => {
  const text = "if true; then sudo git log --oneline -5 | grep \"a b\" > out; fi # see\nA=1 npm-check /work/x.sh";
  const { words, all } = shown(text, "bash");
  expect(words("title")).toEqual(["sudo", "git", "grep"]);
  expect(words("attr")).toEqual(["--oneline", "-5"]);
  expect(words("string")).toEqual(['"a b"']);
  expect(words("keyword")).toEqual(["if", "then", "fi"]);
  expect(words("comment")).toEqual(["# see"]);
  expect(all).toBe(text);
});

test("nothing of a code is taken for a page, and an unknown language stays as it is", () => {
  const text = "echo '<img src=x onerror=alert(1)>' <b> &amp;";
  for (const language of ["bash", "klingon", ""]) {
    const { all, container } = shown(text, language);
    expect(all).toBe(text);
    expect(container.querySelector("img, b")).toBeNull();
  }
});
