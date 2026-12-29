import { useEffect, useRef } from "react";

/** What the keys can do that no button on the page does. */
export interface KeyActions {
  move: (step: 1 | -1) => void;
  /** Starts a new request, ready to type. */
  start: () => void;
  /** Closes the viewer, `null` when it is closed. */
  closeViewer: (() => void) | null;
}

/** After a key that does nothing, letters are ignored for this long: it is text typed outside of a field. */
const STRAY = 800;

/** Puts the cursor in the line where the user writes. */
export const write = (): void => document.getElementById("composer")?.focus();

/** Whether letters typed here are text. */
const isField = (target: Element): boolean => target.matches('input:not([type="radio"], [type="checkbox"]), textarea, select');

/**
 * Letters act when nothing is being written. A key that changes files or stops the work only selects its button
 * (`data-arm`): Enter confirms, any other key cancels.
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
        write();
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
      // The arrows of the browser: they go through the answers, and set the width of the viewer.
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
      if (letter(key, latest.current)) event.preventDefault();
      else stray = Date.now();
    };
    document.addEventListener("keydown", press);
    return () => document.removeEventListener("keydown", press);
  }, []);
}

/** Does what a letter means here. Returns whether it meant something. */
function letter(key: string, { move, start, closeViewer }: KeyActions): boolean {
  if (key === "j") move(1);
  else if (key === "k") move(-1);
  else if (key === "/" || key === "i") write();
  else if (key === "n") start();
  else if (key === "p" && closeViewer !== null) closeViewer();
  else return fold(key) || hot(key) || (key === "e" && answer());
  return true;
}

/** Opens or closes the details of this key. */
function fold(key: string): boolean {
  const details = document.querySelector<HTMLDetailsElement>(`details[data-fold="${CSS.escape(key)}"]`);
  if (details === null) return false;
  details.open = !details.open;
  return true;
}

/** Presses the button of this key, or only selects it when it needs a confirmation. */
function hot(key: string): boolean {
  const button = document.querySelector<HTMLElement>(`[data-hot="${CSS.escape(key)}"]:enabled`);
  if (button === null) return false;
  button.focus();
  if (!button.hasAttribute("data-arm")) button.click();
  return true;
}

/** Goes to the first question. */
function answer(): boolean {
  const field = document.querySelector<HTMLInputElement>(".question input");
  field?.focus();
  return field !== null;
}
