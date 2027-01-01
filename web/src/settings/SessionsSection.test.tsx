import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/settings";
import type { Storage, StorageRow } from "../api/settings-types";
import { SessionsSection } from "./SessionsSection";

vi.mock("../api/settings");

const row = (id: string, more: Partial<StorageRow> = {}): StorageRow => ({
  id, title: `Title ${id}`, project: "shop", updated: 1, archived: false, held: "", size: "3.0 MB", why: "", width: 10, ...more,
});
const storage: Storage = {
  count: "3 sessions", archived: "1 archived", size: "27.2 GB", foot: "", said: "",
  rows: [row("a", { updated: 5, why: "2.0 GB of copies of the folder" }), row("b", { updated: 9, held: "It is under way: stop it first" }), row("c", { updated: 7, archived: true })],
};
const onOpen = vi.fn<(id: string) => void>();
const onRemoved = vi.fn<(ids: string[]) => void>();
const show = () => act(async () => render(<SessionsSection onOpen={onOpen} onRemoved={onRemoved} />));
const press = (name: string | RegExp) => act(async () => fireEvent.click(screen.getByRole("button", { name })));
const box = (name: string) => screen.getByRole<HTMLInputElement>("checkbox", { name });
const tick = (name: string) => act(async () => fireEvent.click(box(name)));
const titles = () => screen.getAllByRole("button", { name: /^Title/ }).map((title) => title.textContent);

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(api.getStorage).mockResolvedValue(storage);
  vi.mocked(api.getToll).mockResolvedValue({ count: "2 sessions", size: "6.0 MB", loss: "All goes." });
  vi.mocked(api.cleanSessions).mockResolvedValue({ ...storage, count: "1 session", rows: [storage.rows[1]!] });
});

test("the largest comes first, then in the order that is asked", async () => {
  await show();
  expect(titles()).toEqual(["Title a", "Title b", "Title c"]);
  expect(screen.getByText("2.0 GB of copies of the folder")).toBeTruthy();
  await press("Last change");
  expect(titles()).toEqual(["Title b", "Title c", "Title a"]);
  await press("Last change");
  expect(titles()).toEqual(["Title a", "Title c", "Title b"]);
  await press("Title a");
  expect(onOpen).toHaveBeenCalledWith("a");
});

test("several are deleted once the user has read what is lost, the one under way is not", async () => {
  await show();
  expect(box("Tick Title b").disabled).toBe(true);
  await tick("Tick all");
  expect(api.getToll).toHaveBeenCalledWith(["a", "c"]);
  expect(screen.getByText("2 sessions ticked, frees 6.0 MB")).toBeTruthy();
  await press("Delete");
  expect(screen.getByRole("dialog").textContent).toContain("All goes.");
  expect(api.cleanSessions).not.toHaveBeenCalled();
  await press("Delete, free 6.0 MB");
  expect(api.cleanSessions).toHaveBeenCalledWith("remove", ["a", "c"]);
  expect(onRemoved).toHaveBeenCalledWith(["a", "c"]);
  expect([screen.queryByRole("dialog"), titles()]).toEqual([null, ["Title b"]]);
});

test("what was ticked does not stay when it is out of sight", async () => {
  await show();
  await tick("Tick Title a");
  await press("Archived");
  expect(titles()).toEqual(["Title c"]);
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Delete" }).disabled).toBe(true);
});

test("sessions are put away without a question, and what stays is said", async () => {
  vi.mocked(api.cleanSessions).mockResolvedValue({ ...storage, said: "“Title a” stays: it is under way: stop it first." });
  await show();
  await tick("Tick Title a");
  await press("Archive");
  expect(api.cleanSessions).toHaveBeenCalledWith("archive", ["a"]);
  expect(screen.getByRole("alert").textContent).toContain("stays");
  expect(onRemoved).not.toHaveBeenCalled();
});

test("a new session looks for what to keep in the ones that are ticked", async () => {
  vi.mocked(api.learnFrom).mockRejectedValueOnce(new Error("pick 1 to 10 sessions")).mockResolvedValue("c_new");
  await show();
  await tick("Tick Title a");
  await press("Find what to keep");
  expect(screen.getByRole("alert").textContent).toBe("pick 1 to 10 sessions");
  await press("Find what to keep");
  expect(api.learnFrom).toHaveBeenLastCalledWith(["a"]);
  expect(onOpen).toHaveBeenCalledWith("c_new");
});
