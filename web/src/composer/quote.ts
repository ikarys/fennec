import { useEffect, useRef } from "react";

/** The event that carries a passage to the line one writes in. */
const QUOTED = "fennec:quoted";

/** What it carries. */
interface Quoted {
  passage: string;
  /** The conversation it was said in. */
  of: string;
}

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

/** Hands a passage to the line of its conversation, wherever it is on the page. */
export function quote(passage: string, of: string): void {
  window.dispatchEvent(new CustomEvent<Quoted>(QUOTED, { detail: { passage, of } }));
}

/** Receives the passages of a conversation handed with {@link quote}. */
export function useQuoted(of: string, take: (passage: string) => void): void {
  const latest = useRef(take);
  latest.current = take;
  useEffect(() => {
    const hear = (event: Event): void => {
      const { passage, of: from } = (event as CustomEvent<Quoted>).detail;
      if (from === of) latest.current(passage);
    };
    window.addEventListener(QUOTED, hear);
    return () => window.removeEventListener(QUOTED, hear);
  }, [of]);
}
