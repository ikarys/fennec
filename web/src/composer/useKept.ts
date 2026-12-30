import { useReducer } from "react";

/**
 * What is typed in one place and not sent yet. It stays there, through a reload too.
 *
 * The changes made with a setter go to the place it was given for, even when another one is shown since.
 */
export function useKept(place: string): [string, (change: (now: string) => string) => void] {
  const [, redraw] = useReducer((times: number) => times + 1, 0);
  const name = `draft ${place}`;
  const read = (): string => localStorage.getItem(name) ?? "";
  const change = (to: (now: string) => string): void => {
    const next = to(read());
    if (next === "") localStorage.removeItem(name);
    else localStorage.setItem(name, next);
    redraw();
  };
  return [read(), change];
}
