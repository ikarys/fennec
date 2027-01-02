import { act, createEvent, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/client";
import type { Listener } from "../api/events";
import { listen } from "../api/events";
import type { Item } from "../api/types";
import { App } from "../app/App";
import { brain, makeBranch, makeEntry, makeItem, makeTree } from "../testing-items";
import { SESSION } from "../tree/useDrag";

vi.mock("../api/client");
vi.mock("../api/events");

const files = [{ part: "log", label: "Chat", count: null, calls: false }, { part: "files", label: "Files", count: null, calls: false }] as Item["tabs"];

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
  vi.mocked(api.getFiling).mockResolvedValue([]);
  vi.mocked(api.getTree).mockResolvedValue(makeTree([makeBranch("shop", [makeEntry("c_1"), makeEntry("c_2"), makeEntry("c_3")])]));
  vi.mocked(api.getItem).mockImplementation(async (id) => makeItem({ id, title: `Title of ${id}`, tabs: files }));
  vi.mocked(api.act).mockImplementation(async (id) => makeItem({ id, title: `Title of ${id}`, tabs: files }));
});
const start = async (at: string) => {
  window.location.hash = at;
  await act(async () => void render(<App />));
};
const press = (key: string) => act(async () => void fireEvent.keyDown(document.body, { key }));
const click = (what: HTMLElement, how = {}) => act(async () => void fireEvent.click(what, how));
const leaf = (id: string) => document.querySelector(`.leaf[data-id="${id}"]`) as HTMLElement;
const titles = () => screen.getAllByRole("heading", { level: 2 }).map((title) => title.textContent);
const side = (at: number) => document.querySelector(`.app__work[data-side="${at}"]`) as HTMLElement;
const line = (at: number) => within(side(at)).getByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
const where = () => window.location.hash;

test("a session opens beside the other one, and the keys act where the user is", async () => {
  await start("c_1");
  await click(leaf("c_2"), { ctrlKey: true });
  expect([where(), titles()]).toEqual(["#c_1+*c_2", ["Title of c_1", "Title of c_2"]]);
  // The one at the other side is stepped over.
  await press("k");
  expect(where()).toBe("#c_1+*c_2");
  await press("j");
  expect([where(), titles()]).toEqual(["#c_1+*c_3", ["Title of c_1", "Title of c_3"]]);
  await press("o");
  expect(where()).toBe("#c_1+c_3");
  await press("i");
  expect(document.activeElement).toBe(line(0));
  act(() => line(0).blur());
  // It is there already: it is gone to, never shown twice.
  await click(leaf("c_3"));
  expect(where()).toBe("#c_1+*c_3");
  await press("u");
  expect([where(), titles()]).toEqual(["#c_1", ["Title of c_1"]]);
});

test("words go to the session of their side, and what is typed at the other one stays", async () => {
  await start("c_1+c_2");
  fireEvent.change(line(0), { target: { value: "for the first" } });
  await click(line(1));
  expect(where()).toBe("#c_1+*c_2");
  fireEvent.change(line(1), { target: { value: "for the second" } });
  await act(async () => void fireEvent.keyDown(line(1), { key: "Enter" }));
  expect(api.act).toHaveBeenLastCalledWith("c_2", "messages", { text: "for the second", files: [], typed: true });
  const kept = line(0);
  expect([kept.value, line(1).value]).toEqual(["for the first", ""]);
  // Alone again, it is the same one: nothing was lost of where it was.
  await press("u");
  expect(line(0)).toBe(kept);
});

test("a request made at one side takes that side, wherever the user went meanwhile", async () => {
  let make = (_: Item): void => undefined;
  vi.mocked(api.createItem).mockReturnValue(new Promise((done) => (make = done)));
  await start("c_1+c_2");
  await press("n");
  expect(where()).toBe("#+c_2");
  fireEvent.change(line(0), { target: { value: "Add a card" } });
  await act(async () => void fireEvent.keyDown(line(0), { key: "Enter" }));
  await press("o");
  await act(async () => make(makeItem({ id: "c_9" })));
  expect([where(), titles()]).toEqual(["#c_9+*c_2", ["Title of c_9", "Title of c_2"]]);
});

test("what stands beside a session takes the room of the other one, and gives it back", async () => {
  await start("c_1+*c_2");
  await press("v");
  expect([side(0).hidden, side(1).hidden, screen.getByRole("region", { name: "Files" }).closest(".app__aside") !== null]).toEqual([true, false, true]);
  // Going to the other side shows it: its session is never under something.
  await press("o");
  expect([side(0).hidden, side(1).hidden, document.querySelector(".app__aside")]).toEqual([false, false, null]);
  await press("o");
  await click(within(side(1)).getByRole("button", { name: "Close the split" }));
  expect(side(0).hidden).toBe(false);
});

test("a session dragged from the tree opens at the side it is dropped on", async () => {
  await start("c_1");
  const panes = document.querySelector(".panes") as HTMLElement;
  panes.getBoundingClientRect = () => new DOMRect(0, 0, 1000, 500);
  const drag = (kind: "dragOver" | "drop", types: string[], clientX: number) => {
    const event = createEvent[kind](line(0), { dataTransfer: { types, getData: () => "c_2" } });
    Object.defineProperty(event, "clientX", { value: clientX });
    return act(async () => void fireEvent(line(0), event));
  };
  await drag("dragOver", ["Files"], 200);
  expect(document.querySelector(".panes__land")).toBeNull();
  await drag("dragOver", ["text/plain", SESSION], 200);
  expect(document.querySelector<HTMLElement>(".panes__land")?.dataset.side).toBe("0");
  await drag("drop", ["text/plain", SESSION], 200);
  expect([where(), titles(), document.querySelector(".panes__land")]).toEqual(["#c_2+c_1", ["Title of c_2", "Title of c_1"], null]);
});

test("a session that is deleted leaves its room to the other one", async () => {
  await start("c_1+*c_2");
  const row = leaf("c_1").closest(".leafline") as HTMLElement;
  await click(within(row).getByRole("button", { name: "Delete" }));
  await click(within(screen.getByRole("dialog")).getByRole("button", { name: "Delete" }));
  expect([where(), titles()]).toEqual(["#c_2", ["Title of c_2"]]);
});

test("both sides follow the server, and come back together from another screen", async () => {
  await start("c_1+*c_2");
  vi.mocked(api.getItem).mockImplementation(async (id) => makeItem({ id, title: `New title of ${id}`, updated: 9_999_999_999 }));
  await act(async () => server.onChange({ id: "c_1" }));
  expect(titles()).toEqual(["New title of c_1", "New title of c_2"]);
  await click(screen.getByRole("button", { name: "Machine" }));
  await click(screen.getByRole("button", { name: /^Sessions/ }));
  expect(where()).toBe("#c_1+*c_2");
});

test("the edge between the sides moves with the arrows, and is remembered", async () => {
  await start("c_1+c_2");
  const edge = screen.getByRole("separator", { name: "Width of the left side" });
  fireEvent.keyDown(edge, { key: "ArrowRight" });
  expect([edge.getAttribute("aria-valuenow"), localStorage.getItem("splitCut")]).toEqual(["52", "52"]);
  fireEvent.doubleClick(edge);
  expect(edge.getAttribute("aria-valuenow")).toBe("50");
});
