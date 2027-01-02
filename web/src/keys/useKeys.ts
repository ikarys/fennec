import { useEffect, useRef } from "react";

/** What the keys can do that no button on the page does. */
export interface KeyActions {
  move: (step: 1 | -1) => void;
  /** Starts a new request, ready to type. */
  start: () => void;
  /** Finds a session or a screen by typing. */
  find: () => void;
  /** Shows every key. */
  keys: () => void;
  /** Goes to the other side. Whether there is one. */
  turn: () => boolean;
}

/** What a key can act on: not what is hidden, kept for later, nor the side the user is not in. */
const inReach = (one: HTMLElement): boolean => one.closest("[hidden], [data-off]") === null;

/** After a key that does nothing, letters are ignored for this long: it is text typed outside of a field. */
const STRAY = 800;

/** Puts the cursor where the user writes: the request of a prepared session, else the line. */
export const write = (): void => {
  // Several screens have a line, and each side.
  const lines = [...document.querySelectorAll<HTMLElement>("#request, .composer__input")];
  lines.find(inReach)?.focus();
};

/** Goes to the line. Whether `/` belongs there: it starts a command, where nothing is written. */
const command = (): boolean => {
  write();
  const line = document.activeElement;
  return line instanceof HTMLTextAreaElement && line.matches(".composer__input") && line.value === "";
};

/** Whether letters typed here are text. */
const isField = (target: Element): boolean => target.matches('input:not([type="radio"], [type="checkbox"]), textarea, select');

/**
 * Letters act when nothing is being written. A key that changes files or stops the work only selects its button
 * (`data-arm`): Enter confirms, any other key cancels. With Alt a letter presses its button from anywhere, at once: that is
 * never text, nor a mistake.
 */
export function useKeys(actions: KeyActions): void {
  const latest = useRef(actions);
  latest.current = actions;
  useEffect(() => {
    let stray = 0;
    const press = (event: KeyboardEvent): void => {
      const target = event.target as HTMLElement;
      const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
      if ((event.ctrlKey || event.metaKey) && key === "k") {
        event.preventDefault();
        if (!document.querySelector("dialog[open]")) latest.current.find();
        return;
      }
      if (event.altKey && !event.ctrlKey && !event.metaKey && key.length === 1 && !document.querySelector("dialog[open]")) {
        if (hot(key, true)) event.preventDefault();
        return;
      }
      if (event.ctrlKey || event.metaKey || event.altKey || document.querySelector("dialog[open]")) return;
      if (isField(target)) {
        if (key === "Escape") target.blur();
        return;
      }
      if (key === "Enter" || key === "Tab" || key === "Shift") return;
      if (target.hasAttribute("data-arm")) {
        target.blur();
        // A space typed by mistake would press it too.
        if (key === " ") event.preventDefault();
      }
      const arrow = key === "ArrowDown" || key === "ArrowUp";
      // The arrows of the browser: they go through the answers.
      if (key === " " || (arrow && target.matches("input"))) return;
      if (arrow) {
        event.preventDefault();
        latest.current.move(key === "ArrowDown" ? 1 : -1);
        return;
      }
      if (key.length !== 1 || Date.now() - stray <= STRAY) {
        if (key.length === 1) stray = Date.now();
        return;
      }
      if (key === "/") {
        // Typed in the line by the browser itself.
        if (!command()) event.preventDefault();
        return;
      }
      if (letter(key, latest.current)) event.preventDefault();
      else stray = Date.now();
    };
    document.addEventListener("keydown", press);
    return () => document.removeEventListener("keydown", press);
  }, []);
}

/** Does what a letter means here. Returns whether it meant something. */
function letter(key: string, { move, start, keys, turn }: KeyActions): boolean {
  if (key === "j") move(1);
  else if (key === "k") move(-1);
  else if (key === "i") write();
  else if (key === "n") start();
  else if (key === "?") keys();
  else if (key === "o") return turn();
  else return hot(key) || (key === "e" && answer());
  return true;
}

/** Presses the button of this key, or only selects it when it needs a confirmation and the user is not `sure`. */
function hot(key: string, sure = false): boolean {
  const buttons = [...document.querySelectorAll<HTMLElement>(`[data-hot="${CSS.escape(key)}"]:enabled`)];
  const button = buttons.find(inReach);
  if (button === undefined) return false;
  // Who is writing goes on writing.
  if (!sure) button.focus();
  if (sure || !button.hasAttribute("data-arm")) button.click();
  return true;
}

/** Goes to the first question. */
function answer(): boolean {
  const field = [...document.querySelectorAll<HTMLInputElement>(".question input")].find(inReach);
  field?.focus();
  return field !== undefined;
}
