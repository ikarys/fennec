import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { ComposerState } from "../api/types";
import { Composer } from "./Composer";

const state: ComposerState = {
  target: "Say", placeholder: "Say what you want", next: "", leave: "", can_send: true, can_stop: false, can_hand_over: true,
};
const setup = (changes: Partial<ComposerState> = {}, sent = true) => {
  const onSend = vi.fn<(text: string) => Promise<boolean>>().mockResolvedValue(sent);
  const onMove = vi.fn<(step: 1 | -1) => void>();
  const onHandOver = vi.fn<(text: string) => Promise<boolean>>().mockResolvedValue(sent);
  render(
    <Composer
      state={{ ...state, ...changes }}
      closed={false}
      error=""
      onSend={onSend}
      onMove={onMove}
      onStop={async () => undefined}
      onHandOver={onHandOver}
    />,
  );
  return { onSend, onHandOver, onMove, field: screen.getByRole<HTMLTextAreaElement>("textbox") };
};

test("Enter sends and empties the line, Shift+Enter does not", async () => {
  const { onSend, field } = setup();
  fireEvent.change(field, { target: { value: " hello " } });
  fireEvent.keyDown(field, { key: "Enter", shiftKey: true });
  expect(onSend).not.toHaveBeenCalled();
  await act(async () => fireEvent.keyDown(field, { key: "Enter" }));
  expect(onSend).toHaveBeenCalledWith("hello");
  expect(field.value).toBe("");
});

test("what was refused stays in the line", async () => {
  const { field } = setup({}, false);
  fireEvent.change(field, { target: { value: "hello" } });
  await act(async () => fireEvent.keyDown(field, { key: "Enter" }));
  expect(field.value).toBe("hello");
});

test("what is written goes with the work handed over", async () => {
  const { onHandOver, field } = setup();
  fireEvent.change(field, { target: { value: "a loyalty card" } });
  await act(async () => fireEvent.click(screen.getByRole("button", { name: /leave you/ })));
  expect(onHandOver).toHaveBeenCalledWith("a loyalty card");
  expect(field.value).toBe("");
});

test("nothing is sent while the agent answers", () => {
  const { onSend, field } = setup({ can_send: false });
  fireEvent.change(field, { target: { value: "hello" } });
  fireEvent.keyDown(field, { key: "Enter" });
  expect(onSend).not.toHaveBeenCalled();
});

test("the arrows move in the queue from an empty line only", () => {
  const { onMove, field } = setup();
  fireEvent.keyDown(field, { key: "ArrowDown" });
  fireEvent.change(field, { target: { value: "hello" } });
  fireEvent.keyDown(field, { key: "ArrowUp" });
  expect(onMove.mock.calls).toEqual([[1]]);
});

test("Tab takes the next step into the line, Enter alone sends nothing", async () => {
  const { onSend, field } = setup({ next: "add the tests" });
  expect(field.placeholder).toBe("add the tests");
  await act(async () => fireEvent.keyDown(field, { key: "Enter" }));
  expect(onSend).not.toHaveBeenCalled();
  expect(fireEvent.keyDown(field, { key: "Tab", shiftKey: true })).toBe(true);
  expect(field.value).toBe("");
  // Tab is taken from the page only while there is something to take.
  expect(fireEvent.keyDown(field, { key: "Tab" })).toBe(false);
  expect(field.value).toBe("add the tests");
  expect(fireEvent.keyDown(field, { key: "Tab" })).toBe(true);
  await act(async () => fireEvent.keyDown(field, { key: "Enter" }));
  expect(onSend).toHaveBeenCalledWith("add the tests");
});

test("the next step can be taken with the mouse", () => {
  const { field } = setup({ next: "add the tests" });
  fireEvent.click(screen.getByRole("button", { name: /Use/ }));
  expect(field.value).toBe("add the tests");
  expect(document.activeElement).toBe(field);
  expect(screen.queryByRole("button", { name: /Use/ })).toBeNull();
});

test("the line offers what can be done now", () => {
  setup({ can_stop: true, can_hand_over: false });
  expect(screen.getByRole("button", { name: /Stop/ })).toBeTruthy();
  expect(screen.queryByRole("button", { name: /leave you/ })).toBeNull();
});
