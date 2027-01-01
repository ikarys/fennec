import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/client";
import type { Factory } from "../api/factory-types";
import type { Listener } from "../api/events";
import { listen } from "../api/events";
import { App } from "../app/App";
import { brain, makeAgent, makeFace, makeFactory, makeFlow, makeItem, makeRow, makeTaskLine, makeTree } from "../testing-items";

vi.mock("../api/client");
vi.mock("../api/events");

let server: Listener;
beforeEach(() => {
  vi.mocked(listen).mockImplementation((listener) => {
    server = listener;
    return () => undefined;
  });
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
const job = { face: makeFace("a1", "Sam"), flow: "Feature", canvas: null, trail: [] };

test("it is read only when it is looked at, and says how many works wait", async () => {
  await start("");
  expect(api.getFactory).not.toHaveBeenCalled();
  await press("Factory, 1 for you");
  expect(window.location.hash).toBe("#factory");
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Tasks");
  await act(async () => server.onChange({}));
  expect(api.getFactory).toHaveBeenCalledTimes(2);
});

test("the works are in their lots, and each action goes to its work", async () => {
  const lots = [
    { name: "For you", calls: true, rows: [makeRow("c_1", { can: ["aside"], sign: "question", tone: "needs", label: "Needs you" })] },
    { name: "Working now", calls: false, rows: [makeRow("c_2", { can: ["stop"] })] },
    { name: "In line", calls: false, rows: [makeRow("c_3", { can: ["first", "remove"] })] },
    { name: "Planned", calls: false, rows: [makeRow("a1", { opens: false, can: ["run"] })] },
  ];
  vi.mocked(api.getFactory).mockResolvedValue(makeFactory({ lots, agent: makeAgent() }));
  await start("factory/agent/a1");
  expect(within(screen.getByRole("region", { name: "For you" })).getByText("Needs you")).toBeTruthy();
  await press("Set aside: nothing more to do: Title of c_1");
  await press("Stop: Title of c_2");
  expect(vi.mocked(api.act).mock.calls).toEqual([
    ["c_1", "discard", { done: true }],
    ["c_2", "stop"],
  ]);
  await press("Do it first: Title of c_3");
  await press("Remove: Title of c_3");
  await press("Run it now: Title of a1");
  expect(vi.mocked(api.manage).mock.calls.map(([what]) => what)).toEqual(["works/c_3/first", "works/c_3/remove", "agents/a1/run"]);
});

test("a work opens in the factory, and the session left behind is found again", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(makeFactory({ board: [{ key: "shop", name: "shop", calls: false, sum: "", folded: false, lines: [makeTaskLine("c_7", { task: "" })] }] }));
  vi.mocked(api.getItem).mockImplementation(async (id) => makeItem({ id, title: `Title of ${id}`, job: id === "c_7" ? job : null, factory: id === "c_7" }));
  await start("c_1");
  await press("Factory, 1 for you");
  await press(/Title of c_7/);
  expect(window.location.hash).toBe("#factory/work/c_7");
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Title of c_7");
  expect(screen.getByText("Sam, Feature")).toBeTruthy();
  expect(screen.queryByRole("combobox", { name: "Group" })).toBeNull();
  await press("Sessions");
  expect(window.location.hash).toBe("#c_1");
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Title of c_1");
});

test("a work opened from a notification is shown in the factory", async () => {
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_7", title: "Of the factory", job, factory: true }));
  await start("c_7");
  expect(screen.getByRole("button", { name: /^Factory, / }).getAttribute("aria-current")).toBe("page");
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Of the factory");
});

test("work is given to who is picked, where it is picked, and a refusal keeps the words", async () => {
  await start("factory");
  const line = screen.getByRole<HTMLTextAreaElement>("textbox", { name: "New task" });
  fireEvent.change(screen.getByRole("combobox", { name: "Who does it" }), { target: { value: "w1" } });
  fireEvent.change(line, { target: { value: "Add a cart" } });
  vi.mocked(api.manage).mockRejectedValueOnce(new Error("Sam is paused"));
  await act(async () => void fireEvent.keyDown(line, { key: "Enter" }));
  expect([screen.getByRole("alert").textContent, line.value]).toEqual(["Sam is paused", "Add a cart"]);
  await press("Give to Feature");
  expect(api.manage).toHaveBeenLastCalledWith("tasks", { to: "w1", project: "/home/me/shop", text: "Add a cart" });
  expect(line.value).toBe("");
});

test("the same work is not given twice, and one tick is kept before the next", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(makeFactory({ agent: makeAgent() }));
  await start("factory/agent/a1");
  let answer = (): void => undefined;
  vi.mocked(api.manage).mockImplementation(() => new Promise((resolve) => (answer = () => resolve("c_9"))));
  const zoo = screen.getByRole<HTMLInputElement>("checkbox", { name: "zoo" });
  const shop = screen.getByRole<HTMLInputElement>("checkbox", { name: "shop" });
  await act(async () => void fireEvent.click(zoo));
  expect([zoo.disabled, shop.disabled]).toEqual([true, true]);
  await act(async () => answer());
  expect([zoo.disabled, shop.disabled]).toEqual([false, false]);
  const line = screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Give work" });
  fireEvent.change(line, { target: { value: "Add a cart" } });
  vi.mocked(api.manage).mockClear();
  await act(async () => void fireEvent.keyDown(line, { key: "Enter" }));
  await act(async () => void fireEvent.keyDown(line, { key: "Enter" }));
  await act(async () => answer());
  expect([line.value, vi.mocked(api.manage).mock.calls.length]).toEqual(["", 1]);
});

test("the rules of an agent are kept when they are left, before what is pressed next", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(makeFactory({ agent: makeAgent({ on: false, can_pause: false }) }));
  await start("factory/agent/a1");
  expect(api.getFactory).toHaveBeenLastCalledWith({ agent: "a1", flow: "", task: "", columns: "false", project: "" });
  const mission = screen.getByRole("textbox", { name: "Mission" });
  fireEvent.change(mission, { target: { value: "Write better code" } });
  await act(async () => {
    fireEvent.blur(mission);
    fireEvent.click(screen.getByRole("button", { name: "Start" }));
  });
  await act(async () => void fireEvent.click(screen.getByRole("checkbox", { name: "zoo" })));
  await act(async () => void fireEvent.click(screen.getByRole("checkbox", { name: "Write in a private copy" })));
  fireEvent.change(screen.getByRole("combobox", { name: "Starts" }), { target: { value: "night" } });
  fireEvent.change(screen.getByRole("combobox", { name: "Model" }), { target: { value: "glimmer" } });
  fireEvent.change(screen.getByRole("combobox", { name: "Effort" }), { target: { value: "low" } });
  await press("owl");
  expect(vi.mocked(api.manage).mock.calls).toEqual([
    ["agents/a1", { mission: "Write better code" }],
    ["agents/a1/on", { on: true }],
    ["agents/a1", { projects: ["/home/me/shop", "/home/me/zoo"] }],
    ["agents/a1", { write: false }],
    ["agents/a1", { wake: "night" }],
    ["agents/a1", { model: "glimmer" }],
    ["agents/a1", { effort: "low" }],
    ["agents/a1", { face: "owl" }],
  ]);
});

test("what is typed by mistake in a rule is dropped with Escape", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(makeFactory({ agent: makeAgent() }));
  await start("factory/agent/a1");
  const role = screen.getByRole<HTMLInputElement>("textbox", { name: "Role" });
  act(() => role.focus());
  fireEvent.change(role, { target: { value: "Dev" } });
  await act(async () => void fireEvent.keyDown(role, { key: "Escape" }));
  expect([role.value, vi.mocked(api.manage).mock.calls.length]).toEqual(["Developer", 0]);
});

test("a new agent opens with its name ready to be typed, and is removed once confirmed", async () => {
  vi.mocked(api.manage).mockResolvedValue("a1");
  await start("factory");
  vi.mocked(api.getFactory).mockResolvedValue(makeFactory({ agent: makeAgent({ name: "New agent" }) }));
  await press("New agent");
  expect(window.location.hash).toBe("#factory/agent/a1");
  expect(document.activeElement).toBe(screen.getByRole("textbox", { name: "Name" }));
  await press("Remove");
  const box = screen.getByRole("dialog");
  await act(async () => void fireEvent.click(within(box).getByRole("button", { name: "Remove" })));
  expect(api.manage).toHaveBeenLastCalledWith("agents/a1/remove");
  expect(window.location.hash).toBe("#factory");
});

test("an empty factory offers a ready team", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(makeFactory({ blank: true, agents: [], flows: [] }));
  await start("factory");
  await press("Start with a ready team");
  expect(api.manage).toHaveBeenCalledWith("start-up");
});

test("a workflow is drawn on its page, and each change goes to it", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(makeFactory({ flow: makeFlow() }));
  await start("factory/flow/w1");
  fireEvent.click(await screen.findByRole("button", { name: "Tidy up" }));
  await vi.waitFor(() => expect(api.manage).toHaveBeenCalledWith("flows/w1", { do: "tidy" }));
});

test("an action is over only once what it changed is shown, even when another reading overtook its own", async () => {
  await start("factory");
  const answers: ((factory: Factory) => void)[] = [];
  vi.mocked(api.getFactory).mockImplementation(() => new Promise((done) => answers.push(done)));
  await press("Pause all");
  await act(async () => server.onChange({}));
  expect(answers).toHaveLength(2);
  const waits = () => screen.getByRole<HTMLButtonElement>("button", { name: /all$/ }).disabled;
  await act(async () => answers[0]?.(makeFactory({ status: "Before" })));
  expect(screen.queryByText("Before")).toBeNull();
  expect(waits()).toBe(true);
  await act(async () => answers[1]?.(makeFactory({ status: "After" })));
  expect(screen.getByText("After")).toBeTruthy();
  expect(waits()).toBe(false);
});
