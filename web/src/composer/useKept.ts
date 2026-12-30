import { useReducer } from "react";
import type { Handed } from "../api/types";

/** What is prepared in one place and not sent yet. */
export interface Kept {
  text: string;
  /** The files that go with it. */
  files: Handed[];
}

const nameOf = (place: string): string => `draft ${place}`;
const filesOf = (place: string): string => `files ${place}`;

/** Keeps a text under a name, "" for nothing. */
function keep(name: string, text: string): void {
  if (text === "") localStorage.removeItem(name);
  else localStorage.setItem(name, text);
}

function write(place: string, { text, files }: Kept): void {
  keep(nameOf(place), text);
  keep(filesOf(place), files.length === 0 ? "" : JSON.stringify(files));
}

function read(place: string): Kept {
  const files = JSON.parse(localStorage.getItem(filesOf(place)) ?? "[]") as Handed[];
  return { text: localStorage.getItem(nameOf(place)) ?? "", files };
}

/** Two of them as one, the second under the first. */
export function together(first: Kept, second: Kept): Kept {
  const text = [first.text, second.text].filter((one) => one.trim() !== "").join("\n");
  return { text, files: [...first.files, ...second.files] };
}

/** Moves what is prepared in one place under what is in another: a session that starts takes what was typed before it. */
export function moveKept(from: string, to: string): void {
  const moved = together(read(to), read(from));
  write(from, { text: "", files: [] });
  write(to, moved);
}

/**
 * What is prepared in one place and not sent yet. It stays there, through a reload too.
 *
 * The changes are made to the place they are given for, even when another one is shown since.
 */
export function useKept(place: string): [Kept, (change: (now: Kept) => Partial<Kept>, at?: string) => void] {
  const [, redraw] = useReducer((times: number) => times + 1, 0);
  const change = (to: (now: Kept) => Partial<Kept>, at = place): void => {
    const now = read(at);
    write(at, { ...now, ...to(now) });
    redraw();
  };
  return [read(place), change];
}
