import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { useKeys } from "./useKeys";
import type { KeyActions } from "./useKeys";

const actions = { move: vi.fn<KeyActions["move"]>(), start: vi.fn<() => void>(), closeViewer: null };
const accept = vi.fn<() => void>();
const show = vi.fn<() => void>();

function Page() {
  useKeys(actions);
  return (
    <>
      <textarea id="composer" />
      <button type="button" data-hot="a" data-arm onClick={accept}>
        Accept
      </button>
      <button type="button" data-hot="p" onClick={show}>
        Page
      </button>
      <details data-fold="l">
        <summary>Log</summary>
      </details>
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
  press("l");
  expect(show).toHaveBeenCalledOnce();
  expect(document.querySelector("details")?.open).toBe(true);
  press("/");
  expect(document.activeElement?.id).toBe("composer");
  press("n");
  expect(actions.start).not.toHaveBeenCalled();
  press("Escape");
  press("n");
  expect(actions.start).toHaveBeenCalledOnce();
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
