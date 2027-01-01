import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import * as api from "../api/client";
import type { Line, Pile } from "../api/factory-types";
import { listen } from "../api/events";
import { App } from "../app/App";
import { brain, makeCard, makeFace, makeFactory, makeItem, makeTaskLine, makePile, makeTask, makeTree } from "../testing-items";

vi.mock("../api/client");
vi.mock("../api/events");

beforeEach(() => {
  vi.mocked(listen).mockReturnValue(() => undefined);
  vi.mocked(api.wake).mockResolvedValue(undefined);
  vi.mocked(api.getStatus).mockResolvedValue({ model: "m", served: ["m"], context: 100, tight: 80, reachable: true });
  vi.mocked(api.getBrain).mockResolvedValue(brain);
  vi.mocked(api.getHosts).mockResolvedValue({ ready: [], team: [] });
  vi.mocked(api.getTree).mockImplementation(async () => makeTree([], { works: 1 }));
  vi.mocked(api.getFactory).mockResolvedValue(makeFactory());
  vi.mocked(api.manage).mockResolvedValue("");
});
const start = async (at: string) => {
  window.location.hash = at;
  await act(async () => void render(<App />));
};
const press = (name: string | RegExp) => act(async () => void fireEvent.click(screen.getByRole("button", { name })));
const boardWith = (lines: Line[]) =>
  makeFactory({ board: [{ key: "shop", name: "shop", calls: false, sum: "", folded: false, lines }] });
const kanbanWith = (columns: Pile[]) => makeFactory({ kanban: { columns, projects: [] } });

test("a task written for nobody leaves the line once given", async () => {
  await start("factory");
  const line = screen.getByRole<HTMLTextAreaElement>("textbox", { name: "New task" });
  fireEvent.change(line, { target: { value: "Fix the cart" } });
  expect(screen.getByText("It stays in the list.")).toBeTruthy();
  await press("Add task");
  expect(api.manage).toHaveBeenLastCalledWith("tasks", { to: "", project: "/home/me/shop", text: "Fix the cart" });
  expect(line.value).toBe("");
});

test("the button and the words beside it say what giving it does", async () => {
  await start("factory");
  fireEvent.change(screen.getByRole("combobox", { name: "Who does it" }), { target: { value: "a1" } });
  expect(screen.getByRole("button", { name: "Give to Sam" })).toBeTruthy();
  expect(screen.getByText("Sam works.")).toBeTruthy();
});

test("with only done tasks, it says that nothing is left to do", async () => {
  const done = { key: "done", name: "Done", calls: false, sum: "1", folded: true, lines: [makeTaskLine("t1", { done: true })] };
  vi.mocked(api.getFactory).mockResolvedValue(makeFactory({ board: [done] }));
  await start("factory");
  expect(screen.getByText(/^Nothing to do for now/)).toBeTruthy();
});

test("what is written without a team is shown under the welcome", async () => {
  vi.mocked(api.getFactory).mockResolvedValue({ ...boardWith([makeTaskLine("t1")]), blank: true });
  await start("factory");
  expect(screen.getByRole("button", { name: "Start with a ready team" })).toBeTruthy();
  expect(screen.getByRole("button", { name: /^Title of t1/ })).toBeTruthy();
});

test("ticking a task marks it done", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(boardWith([makeTaskLine("t1", { can: ["give"] })]));
  await start("factory");
  await act(async () => void fireEvent.click(screen.getByRole("checkbox", { name: "Mark as done: Title of t1" })));
  expect(api.manage).toHaveBeenLastCalledWith("tasks/t1/done", { on: true });
});

test("opening a to-do opens its page", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(boardWith([makeTaskLine("t1", { opens: false, task: "t1" })]));
  await start("factory");
  await press(/^Title of t1/);
  expect(window.location.hash).toBe("#factory/task/t1");
});

test("opening a session opens it as a session", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(boardWith([makeTaskLine("s1", { session: true, opens: false, task: "t1" })]));
  await start("factory");
  await press(/^Title of s1/);
  expect(window.location.hash).toBe("#s1");
});

test("opening a work opens it in the factory", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(boardWith([makeTaskLine("c1", { opens: true, task: "" })]));
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c1", title: "Title of c1" }));
  await start("factory");
  await press(/^Title of c1/);
  expect(window.location.hash).toBe("#factory/work/c1");
});

test("giving from the menu gives it to who was picked", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(boardWith([makeTaskLine("t1", { can: ["give"] })]));
  await start("factory");
  await press("Give it to someone: Title of t1");
  const dialog = screen.getByRole("dialog");
  await act(async () => void fireEvent.click(within(dialog).getByRole("button", { name: /Sam/ })));
  expect(api.manage).toHaveBeenLastCalledWith("tasks/t1/give", { to: "a1" });
});

test("removing a task asks first", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(boardWith([makeTaskLine("t1", { can: ["drop"] })]));
  await start("factory");
  vi.mocked(api.manage).mockClear();
  await press("Remove the task: Title of t1");
  expect(screen.getByRole("dialog")).toBeTruthy();
  expect(vi.mocked(api.manage).mock.calls).toEqual([]);
  const dialog = screen.getByRole("dialog");
  await act(async () => void fireEvent.click(within(dialog).getByRole("button", { name: "Remove" })));
  expect(api.manage).toHaveBeenLastCalledWith("tasks/t1/remove");
});

test("the switch to columns reads with columns true and is remembered", async () => {
  await start("factory");
  await press("Columns");
  await vi.waitFor(() =>
    expect(api.getFactory).toHaveBeenLastCalledWith({ agent: "", flow: "", task: "", columns: "true", project: "" }),
  );
  expect(localStorage.getItem("tasksInColumns")).toBe("yes");
});

test("a card dropped on an allowed column posts, on another nothing", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(
    kanbanWith([
      makePile("todo", { name: "To do", hint: "Nothing to do", cards: [makeCard("t1", { to: ["way"] })] }),
      makePile("way", { name: "Under way", hint: "Drop a task here" }),
      makePile("done", { name: "Done", hint: "Drop a task here" }),
    ]),
  );
  await start("factory");
  const card = screen.getByRole("button", { name: /^Title of t1/ }).closest("li");
  expect(card).toBeTruthy();
  vi.mocked(api.manage).mockClear();
  fireEvent.dragStart(card!, { dataTransfer: { setData: () => undefined } });
  const done = document.querySelector('[data-column="done"]') as HTMLElement;
  fireEvent.dragOver(done);
  await act(async () => void fireEvent.drop(done));
  expect(vi.mocked(api.manage).mock.calls).toEqual([]);
  fireEvent.dragStart(card!, { dataTransfer: { setData: () => undefined } });
  const way = document.querySelector('[data-column="way"]') as HTMLElement;
  fireEvent.dragOver(way);
  await act(async () => void fireEvent.drop(way));
  expect(api.manage).toHaveBeenLastCalledWith("tasks/t1/drop", { column: "way" });
});

test("a card dropped on Under way opens the menu", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(
    kanbanWith([
      makePile("todo", { name: "To do", hint: "Nothing to do", cards: [makeCard("t1", { to: ["way"] })] }),
      makePile("way", { name: "Under way", asks: true, hint: "Drop a task here" }),
    ]),
  );
  await start("factory");
  const card = screen.getByRole("button", { name: /^Title of t1/ }).closest("li");
  fireEvent.dragStart(card!, { dataTransfer: { setData: () => undefined } });
  const way = document.querySelector('[data-column="way"]') as HTMLElement;
  fireEvent.dragOver(way);
  await act(async () => void fireEvent.drop(way));
  expect(screen.getByRole("dialog")).toBeTruthy();
  expect(within(screen.getByRole("dialog")).getByRole("button", { name: /Sam/ })).toBeTruthy();
});

test("what is done is put out of sight, where one looks, without a question", async () => {
  const done = makePile("done", { name: "Done", cards: [makeCard("t1", { done: true })] });
  const shop = { value: "/p/shop", label: "shop", on: true, off_limits: false };
  vi.mocked(api.getFactory).mockResolvedValue(makeFactory({ kanban: { columns: [done, makePile("todo", { name: "To do" })], projects: [shop] } }));
  await start("factory");
  await press("Clean");
  expect(api.manage).toHaveBeenLastCalledWith("tasks/clear", { project: "/p/shop" });
});

test("adding a column posts its takers", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(
    kanbanWith([makePile("way", { name: "Under way", asks: true, hint: "Drop a task here" })]),
  );
  await start("factory");
  await press("Column");
  const dialog = screen.getByRole("dialog");
  await act(async () => void fireEvent.click(within(dialog).getByRole("checkbox", { name: /Sam/ })));
  await act(async () => void fireEvent.click(within(dialog).getByRole("button", { name: "Add" })));
  expect(api.manage).toHaveBeenLastCalledWith("columns", { takers: ["a1"] });
});

test("changing a column keeps its takers in the order of the list", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(
    kanbanWith([
      makePile("col1", {
        name: "Sam",
        own: true,
        picks: ["a1"],
        takers: [makeFace("a1", "Sam", "Developer")],
        cards: [],
      }),
    ]),
  );
  await start("factory");
  await press("Change who takes what is dropped here");
  const dialog = screen.getByRole("dialog");
  await act(async () => void fireEvent.click(within(dialog).getByRole("checkbox", { name: /Feature/ })));
  await act(async () => void fireEvent.click(within(dialog).getByRole("button", { name: "Keep" })));
  expect(api.manage).toHaveBeenLastCalledWith("columns/col1", { takers: ["a1", "w1"] });
});

test("removing a column asks the server", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(
    kanbanWith([
      makePile("col1", {
        name: "Sam",
        own: true,
        picks: ["a1"],
        takers: [makeFace("a1", "Sam", "Developer")],
        cards: [],
      }),
    ]),
  );
  await start("factory");
  await press("Change who takes what is dropped here");
  const dialog = screen.getByRole("dialog");
  await act(async () => void fireEvent.click(within(dialog).getByRole("button", { name: "Remove the column" })));
  expect(api.manage).toHaveBeenLastCalledWith("columns/col1/remove");
});

test("the page of a task: title, note, project, give", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(
    makeFactory({
      task: makeTask("t1", {
        title: "Fix cart",
        note: "First line\nSecond",
        folder: "/home/me/shop",
        line: makeTaskLine("t1", { task: "t1", opens: true, label: "Waiting", tone: "needs", sign: "question" }),
      }),
    }),
  );
  await start("factory/task/t1");
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Task");
  const title = screen.getByRole("textbox", { name: "Title" }) as HTMLInputElement;
  expect(title.value).toBe("Fix cart");
  const note = screen.getByRole("textbox", { name: "Note" }) as HTMLTextAreaElement;
  expect(note.value).toBe("First line\nSecond");
  const project = screen.getByRole("combobox", { name: "Project" }) as HTMLSelectElement;
  expect(project.value).toBe("/home/me/shop");
  await act(async () => void fireEvent.change(project, { target: { value: "" } }));
  expect(api.manage).toHaveBeenLastCalledWith("tasks/t1", { project: "" });
  fireEvent.change(title, { target: { value: "Fix the cart" } });
  await act(async () => void fireEvent.blur(title));
  expect(api.manage).toHaveBeenLastCalledWith("tasks/t1", { title: "Fix the cart" });
  expect(screen.queryByRole("option", { name: "Nobody yet" })).toBeNull();
  fireEvent.change(screen.getByRole("combobox", { name: "Who does it" }), { target: { value: "a1" } });
  await press("Give");
  expect(api.manage).toHaveBeenLastCalledWith("tasks/t1/give", { to: "a1" });
});

describe("a task made ready for an agent", () => {
  const format = { tag: "Format", q: "Which format?", why: "", picture: "", options: [{ label: "CSV", why: "" }, { label: "JSON", why: "" }] };
  const refined = { title: "Fix the cart", note: "Its total is wrong.", questions: [format, { ...format, q: "Since when?", options: [] }], remark: "Half of it is done." };
  const open = async () => {
    vi.mocked(api.getFactory).mockResolvedValue(makeFactory({ task: makeTask("t1", { title: "fix teh cart" }) }));
    await start("factory/task/t1");
  };
  const proposal = () => screen.queryByRole("region", { name: "Proposed task" });

  test("is only proposed, until the user keeps it with their answers", async () => {
    vi.mocked(api.refineTask).mockResolvedValue(refined);
    await open();
    fireEvent.change(screen.getByRole("textbox", { name: "What matters in it" }), { target: { value: "shorter" } });
    await press("Refine");
    expect(api.refineTask).toHaveBeenLastCalledWith("t1", "shorter", expect.any(AbortSignal));
    expect(proposal()?.textContent).toContain("Half of it is done.");
    expect(api.manage).not.toHaveBeenCalled();
    await press("Discard");
    expect(proposal()).toBeNull();
    expect(api.manage).not.toHaveBeenCalled();
    await press("Refine");
    fireEvent.click(screen.getByRole("radio", { name: /JSON/ }));
    await press("Use it");
    const settled = [{ q: "Which format?", answer: "JSON" }, { q: "Since when?", answer: "" }];
    expect(api.manage).toHaveBeenLastCalledWith("tasks/t1", { title: "Fix the cart", note: "Its total is wrong.", settled });
    expect(proposal()).toBeNull();
  });

  test("takes what was just typed, and says why it failed", async () => {
    vi.mocked(api.refineTask).mockRejectedValue(new Error("No model answers now"));
    await open();
    const title = screen.getByRole("textbox", { name: "Title" });
    fireEvent.change(title, { target: { value: "fix the card" } });
    fireEvent.blur(title);
    await press("Refine");
    expect(api.manage).toHaveBeenLastCalledWith("tasks/t1", { title: "fix the card" });
    expect(vi.mocked(api.manage).mock.invocationCallOrder[0]).toBeLessThan(vi.mocked(api.refineTask).mock.invocationCallOrder[0] ?? 0);
    expect(screen.getByRole("alert").textContent).toBe("No model answers now");
  });

  test("stops when the user asks, without an error", async () => {
    vi.mocked(api.refineTask).mockImplementation(
      (_id, _wish, signal) => new Promise((_, fail) => signal.addEventListener("abort", () => fail(new Error("aborted")))),
    );
    await open();
    await press("Refine");
    await press("Stop");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByRole("button", { name: "Refine" })).toBeTruthy();
  });
});
