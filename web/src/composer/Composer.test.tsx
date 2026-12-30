import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { Brain, ComposerState, MindChange } from "../api/types";
import { Composer } from "./Composer";

const state: ComposerState = {
  target: "Say", placeholder: "Say what you want", next: "", leave: "", waiting: [], can_stop: false, can_hand_over: true,
};
const setup = (changes: Partial<ComposerState> = {}, sent = true, brain: Brain | null = null) => {
  const onMind = vi.fn<(change: MindChange) => Promise<unknown>>().mockResolvedValue(undefined);
  const onSend = vi.fn<(text: string) => Promise<boolean>>().mockResolvedValue(sent);
  const onMove = vi.fn<(step: 1 | -1) => void>();
  const onUnsay = vi.fn<(at: number) => Promise<boolean>>().mockResolvedValue(true);
  const onHandOver = vi.fn<(text: string) => Promise<boolean>>().mockResolvedValue(sent);
  render(
    <Composer
      place="c_0a"
      state={{ ...state, ...changes }}
      brain={brain}
      onMind={onMind}
      closed={false}
      error=""
      onSend={onSend}
      onMove={onMove}
      onStop={async () => undefined}
      onUnsay={onUnsay}
      onHandOver={onHandOver}
    />,
  );
  return { onMind, onSend, onUnsay, onHandOver, onMove, field: screen.getByRole<HTMLTextAreaElement>("textbox") };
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

test("what waits can be changed in the line, or removed, unless it was read", async () => {
  const waiting = [
    { text: "in red", at: 2, when: "read after this step" },
    { text: "and big", at: 3, when: "read after this step" },
  ];
  const { onUnsay, field } = setup({ waiting });
  expect(screen.getAllByText("read after this step")).toHaveLength(2);
  const press = (name: RegExp, at: number) => act(async () => fireEvent.click(screen.getAllByRole("button", { name })[at]!));
  fireEvent.change(field, { target: { value: "please" } });
  await press(/change it/, 0);
  expect(field.value).toBe("in red\nplease");
  await press(/Remove/, 1);
  expect(onUnsay.mock.calls).toEqual([[2], [3]]);
  onUnsay.mockResolvedValue(false);
  await press(/change it/, 1);
  expect(field.value).toBe("in red\nplease");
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

test("the model and its effort are chosen beside the words, and what that stops is said", () => {
  const pick = (value: string, on: boolean) => ({ value, label: value.toUpperCase(), on, off_limits: false });
  const note = "Glimmer is not loaded: loading it stops Qwen4.";
  const { onMind } = setup({}, true, { models: [pick("glimmer", true), pick("qwen", false)], efforts: [pick("low", false), pick("high", true)], note });
  const menu = (name: RegExp) => screen.getByRole<HTMLSelectElement>("combobox", { name });
  expect([menu(/Model/).value, menu(/Effort/).value]).toEqual(["glimmer", "high"]);
  expect(screen.getByText(note)).toBeTruthy();
  fireEvent.change(menu(/Model/), { target: { value: "qwen" } });
  fireEvent.change(menu(/Effort/), { target: { value: "low" } });
  expect(onMind.mock.calls).toEqual([[{ model: "qwen" }], [{ effort: "low" }]]);
});

test("a model without efforts has one menu", () => {
  setup({}, true, { models: [{ value: "m", label: "M", on: true, off_limits: false }], efforts: [], note: "" });
  expect(screen.getAllByRole("combobox")).toHaveLength(1);
});

test("what is typed stays in its session, through a reload too", async () => {
  let arrive = (_: boolean): void => undefined;
  const line = (place: string) => (
    <Composer
      place={place}
      state={state}
      brain={null}
      closed={false}
      error=""
      onMind={async () => undefined}
      onSend={() => new Promise((done) => (arrive = done))}
      onStop={async () => undefined}
      onUnsay={async () => true}
      onHandOver={async () => true}
      onMove={() => undefined}
    />
  );
  const field = () => screen.getByRole<HTMLTextAreaElement>("textbox");
  const type = (value: string) => fireEvent.change(field(), { target: { value } });
  const { rerender, unmount } = render(line("new"));
  type("hello");
  rerender(line("c_0a"));
  expect(field().value).toBe("");
  type("other");
  unmount();
  const again = render(line("new"));
  expect(field().value).toBe("hello");
  // The session it makes is shown before the answer comes: only the line it left is emptied.
  await act(async () => fireEvent.keyDown(field(), { key: "Enter" }));
  again.rerender(line("c_0a"));
  await act(async () => arrive(true));
  expect(field().value).toBe("other");
  again.rerender(line("new"));
  expect(field().value).toBe("");
});
