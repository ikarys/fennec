import { useEffect, useRef } from "react";

/** The event that carries a passage to the line one writes in. */
const QUOTED = "fennec:quoted";

/** A passage as a markdown quote, each of its lines marked. */
export function asQuote(passage: string): string {
  return passage
    .trim()
    .split("\n")
    .map((line) => `> ${line}`.trimEnd())
    .join("\n");
}

/** What is typed, with a passage to answer added under it and a line left to write the answer. */
export function withQuote(typed: string, passage: string): string {
  const before = typed.trimEnd();
  return `${before === "" ? "" : `${before}\n\n`}${asQuote(passage)}\n`;
}

/** What is typed, with the place of a file the agent was handed added to it. */
export function withFile(typed: string, path: string): string {
  return `${typed}${typed === "" || /\s$/.test(typed) ? "" : " "}${path} `;
}

/** Hands a passage to the line, wherever it is on the page. */
export function quote(passage: string): void {
  window.dispatchEvent(new CustomEvent(QUOTED, { detail: passage }));
}

/** Receives the passages handed with {@link quote}. */
export function useQuoted(take: (passage: string) => void): void {
  const latest = useRef(take);
  latest.current = take;
  useEffect(() => {
    const hear = (event: Event): void => latest.current((event as CustomEvent<string>).detail);
    window.addEventListener(QUOTED, hear);
    return () => window.removeEventListener(QUOTED, hear);
  }, []);
}
