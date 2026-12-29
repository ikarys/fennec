import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/client";
import type { Listener } from "../api/events";
import { listen } from "../api/events";
import { makeEntry, makeItem, makeQueue } from "../testing-items";
import { App } from "./App";

vi.mock("../api/client");
vi.mock("../api/events");

let server: Listener;
beforeEach(() => {
  vi.mocked(listen).mockImplementation((listener) => {
    server = listener;
    return () => undefined;
  });
  vi.mocked(api.wake).mockResolvedValue(undefined);
  vi.mocked(api.getStatus).mockResolvedValue({ model: "m", served: ["m"], context: 100, reachable: true });
  vi.mocked(api.getQueue).mockResolvedValue(makeQueue([makeEntry("c_1"), makeEntry("c_2")]));
  vi.mocked(api.getItem).mockImplementation(async (id) => makeItem({ id, title: `Title of ${id}` }));
});
const start = () => act(async () => void render(<App />));
const heading = () => screen.queryByRole("heading", { level: 2 })?.textContent;

test("it opens on what waits for the user, else on a new request", async () => {
  await start();
  expect(heading()).toBe("New request");
});

test("it opens on what waits for the user", async () => {
  vi.mocked(api.getQueue).mockResolvedValue(makeQueue([makeEntry("c_1")], "needs"));
  await start();
  await act(() => vi.waitFor(() => expect(heading()).toBe("Title of c_1")));
});

test("the first words of a new request make its conversation", async () => {
  vi.mocked(api.createItem).mockResolvedValue(makeItem({ id: "c_9" }));
  vi.mocked(api.act).mockResolvedValue(makeItem({ id: "c_9", title: "Hello" }));
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_9", title: "Hello" }));
  await start();
  const line = screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
  fireEvent.change(line, { target: { value: "Hello" } });
  await act(async () => fireEvent.keyDown(line, { key: "Enter" }));
  expect(api.createItem).toHaveBeenCalledWith("");
  expect(api.act).toHaveBeenCalledWith("c_9", "messages", { text: "Hello" });
  expect([heading(), line.value, window.location.hash]).toEqual(["Hello", "", "#c_9"]);
});

test("a change of the server is read again, an answer that comes too late is not shown", async () => {
  window.location.hash = "c_1";
  await start();
  expect(heading()).toBe("Title of c_1");
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_1", title: "Newer", updated: 5 }));
  await act(async () => server.onChange({ id: "c_1" }));
  expect(heading()).toBe("Newer");
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_1", title: "Older", updated: 4 }));
  await act(async () => server.onChange({ id: "c_1" }));
  expect(heading()).toBe("Newer");
});

test("a refusal is said in the words of the server", async () => {
  window.location.hash = "c_1";
  await start();
  vi.mocked(api.act).mockRejectedValue(new Error("conversation is busy"));
  const line = screen.getByRole("textbox", { name: "Message" });
  fireEvent.change(line, { target: { value: "Hello" } });
  await act(async () => fireEvent.keyDown(line, { key: "Enter" }));
  expect(screen.getByRole("alert").textContent).toBe("conversation is busy");
});

test("a lost server is said until it is back", async () => {
  await start();
  act(() => server.onLost());
  expect(screen.getByText("Fennec is not running")).toBeTruthy();
  await act(async () => server.onOpen());
  expect(screen.queryByText("Fennec is not running")).toBeNull();
});

test("a project shows its own conversations and leaves the ones of others", async () => {
  window.location.hash = "c_1";
  await start();
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_1", project: { key: "other", folder: "", label: "other", needs: 0 } }));
  await act(async () => server.onChange({}));
  await act(async () => server.onOpen());
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "shop" })));
  expect(api.getQueue).toHaveBeenLastCalledWith("/home/me/shop");
});

test("a request in a picked folder is written right away", async () => {
  vi.mocked(api.listFolders).mockResolvedValue({ path: "", parent: null, exact: true, folders: [] });
  vi.mocked(api.createItem).mockResolvedValue(makeItem({ id: "c_9" }));
  await start();
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "New" })));
  fireEvent.change(screen.getByLabelText("Folder to work in"), { target: { value: "~/shop" } });
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Start" })));
  expect(api.createItem).toHaveBeenCalledWith("~/shop");
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.activeElement?.id).toBe("composer");
});
