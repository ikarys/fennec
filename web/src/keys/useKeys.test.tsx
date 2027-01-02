import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { useKeys } from "./useKeys";
import type { KeyActions } from "./useKeys";

const actions = { move: vi.fn<KeyActions["move"]>(), start: vi.fn<() => void>(), keys: vi.fn<() => void>(), find: vi.fn<() => void>() };
const accept = vi.fn<() => void>();
const show = vi.fn<() => void>();

function Page() {
  useKeys(actions);
  return (
    <>
      <textarea className="composer__input" />
      <button type="button" data-hot="a" data-arm onClick={accept}>
        Accept
      </button>
      <button type="button" data-hot="p" onClick={show}>
        Page
      </button>
    </>
  );
}
const press = (key: string) => fireEvent.keyDown(document.activeElement ?? document.body, { key });
const focused = () => document.activeElement?.textContent;

test("a key that changes files only selects its button", () => {
  render(<Page />);
  press("a");
  expect([focused(), accept.mock.calls.length]).toEqual(["Accept", 0]);
  press("j");
  expect(document.activeElement).toBe(document.body);
  expect(actions.move).toHaveBeenCalledWith(1);
});

test("letters act out of a field, and are text inside", () => {
  render(<Page />);
  press("p");
  expect(show).toHaveBeenCalledOnce();
  press("i");
  expect(document.activeElement?.className).toBe("composer__input");
  press("n");
  expect(actions.start).not.toHaveBeenCalled();
  press("Escape");
  press("n");
  expect(actions.start).toHaveBeenCalledOnce();
  press("?");
  expect(actions.keys).toHaveBeenCalledOnce();
});

test("text typed outside of a field does nothing", () => {
  vi.useFakeTimers({ now: 10_000 });
  render(<Page />);
  for (const letter of "zap") press(letter);
  expect(focused()).not.toBe("Accept");
  vi.advanceTimersByTime(1000);
  press("a");
  expect(focused()).toBe("Accept");
  vi.useRealTimers();
});

test("nothing acts behind an open window", () => {
  render(<Page />);
  const dialog = document.createElement("dialog");
  dialog.setAttribute("open", "");
  document.body.append(dialog);
  press("n");
  expect(actions.start).not.toHaveBeenCalled();
  dialog.remove();
  expect(screen.getByText("Accept")).toBeTruthy();
});

test("a slash goes to the line, and is typed there when it is empty", () => {
  render(<Page />);
  const line = screen.getByRole<HTMLTextAreaElement>("textbox");
  // `false` when the browser is kept from typing it.
  expect(press("/")).toBe(true);
  expect(document.activeElement).toBe(line);
  line.value = "a page";
  press("Escape");
  expect(press("/")).toBe(false);
  expect(document.activeElement).toBe(line);
});

test("with Alt a letter presses its button while one writes, which goes on", () => {
  accept.mockClear();
  render(<Page />);
  press("i");
  const line = document.activeElement;
  press("a");
  expect(accept).not.toHaveBeenCalled();
  expect(fireEvent.keyDown(line ?? document.body, { key: "a", altKey: true })).toBe(false);
  expect(accept).toHaveBeenCalledOnce();
  expect(document.activeElement).toBe(line);
  // AltGr writes a character.
  fireEvent.keyDown(line ?? document.body, { key: "a", altKey: true, ctrlKey: true });
  expect(accept).toHaveBeenCalledOnce();
});

test("Ctrl+K finds from anywhere, even while writing, but not over a window", () => {
  render(<Page />);
  document.querySelector<HTMLElement>(".composer__input")?.focus();
  fireEvent.keyDown(document.activeElement ?? document.body, { key: "k", ctrlKey: true });
  expect(actions.find).toHaveBeenCalledOnce();
  const over = document.body.appendChild(Object.assign(document.createElement("dialog"), { open: true }));
  fireEvent.keyDown(document.body, { key: "k", ctrlKey: true });
  expect(actions.find).toHaveBeenCalledOnce();
  over.remove();
});
