import { useReducer } from "react";

const nameOf = (place: string): string => `draft ${place}`;

/** Writes what is typed in one place, "" for nothing. */
function write(place: string, text: string): void {
  if (text === "") localStorage.removeItem(nameOf(place));
  else localStorage.setItem(nameOf(place), text);
}

/**
 * Moves what is typed in one place under what is typed in another, changed on the way: a session that starts takes
 * the words typed before it.
 */
export function moveKept(from: string, to: string, change: (now: string) => string): void {
  const typed = [to, from].map((place) => localStorage.getItem(nameOf(place)) ?? "").filter((text) => text !== "");
  write(from, "");
  write(to, change(typed.join("\n")));
}

/**
 * What is typed in one place and not sent yet. It stays there, through a reload too.
 *
 * The changes made with a setter go to the place it was given for, even when another one is shown since.
 */
export function useKept(place: string): [string, (change: (now: string) => string) => void] {
  const [, redraw] = useReducer((times: number) => times + 1, 0);
  const read = (): string => localStorage.getItem(nameOf(place)) ?? "";
  const change = (to: (now: string) => string): void => {
    write(place, to(read()));
    redraw();
  };
  return [read(), change];
}
