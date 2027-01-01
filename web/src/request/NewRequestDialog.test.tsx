import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/client";
import type { Folders } from "../api/types";
import { makeFolders } from "../testing-items";
import { NewRequestDialog } from "./NewRequestDialog";

vi.mock("../api/client");

const docs = { name: "Docs", path: "~/docs" };
const guides = { name: "Guides", path: "~/docs/guides" };
const old = { name: "Old", path: "~/docs/old" };

/** What the server says of each path. */
const home: Record<string, Folders> = {
  "": makeFolders({ folders: [{ name: "Art", path: "~/art" }, docs] }),
  "~/docs": makeFolders({ path: "~/docs", parent: "", trail: [docs], folders: [guides, old] }),
  "~/docs/old": makeFolders({ path: "~/docs/old", parent: "~/docs", trail: [docs, old] }),
  "~/docs/My": makeFolders({ path: "~/docs", parent: "", exact: false, unfinished: "My", trail: [docs] }),
  "/mnt/c": makeFolders({ path: "/mnt/c", folders: [{ name: "Users", path: "/mnt/c/Users" }] }),
};

beforeEach(() => {
  vi.mocked(api.makeFolder).mockReset();
  vi.mocked(api.listFolders).mockReset();
  vi.mocked(api.listFolders).mockImplementation(async (path) => {
    const listed = home[path];
    if (!listed) throw new Error("Cannot read folders.");
    return listed;
  });
});

/** Opens the dialog on a folder, and waits for its list. */
async function open(initial = "", onStart = vi.fn<(folder: string) => Promise<unknown>>().mockResolvedValue(undefined)) {
  const onClose = vi.fn<() => void>();
  await act(async () => void render(<NewRequestDialog initial={initial} onStart={onStart} onClose={onClose} />));
  return { onStart, onClose };
}

const field = (): HTMLInputElement => screen.getByLabelText("Folder to work in");
const list = (): HTMLElement => screen.getByRole("group", { name: "Folders" });
const button = (name: string): HTMLElement => screen.getByRole("button", { name });
const press = (name: string): Promise<void> => act(async () => void fireEvent.click(button(name)));
const type = (value: string): Promise<void> => act(async () => void fireEvent.change(field(), { target: { value } }));
/** A key, where the keyboard is. */
const key = (name: string): Promise<void> => act(async () => void fireEvent.keyDown(document.activeElement ?? document.body, { key: name }));
/** What the keyboard is on. */
const focused = (): string | null | undefined => document.activeElement?.textContent;

test("it opens on the last folder, and says what it does", async () => {
  await open("~/docs");
  expect(field().value).toBe("~/docs");
  expect(field().placeholder).toBe("Pick a folder below or type its path");
  expect(button("Guides")).toBeTruthy();
  expect(field().getAttribute("aria-describedby")).toBe(screen.getByText(/^It gets a private copy/).id);
});

test("a folder that is picked is written and listed, and Enter starts in it", async () => {
  const { onStart } = await open();
  await press("Docs");
  expect(field().value).toBe("~/docs");
  expect(button("Guides")).toBeTruthy();
  expect(document.activeElement).toBe(field());
  await key("Enter");
  expect(onStart).toHaveBeenCalledWith("~/docs");
});

test("the places and the folders above are one click away", async () => {
  await open("~/docs/old");
  expect(button("Home").getAttribute("aria-current")).toBe("true");
  expect(button("C:").getAttribute("aria-current")).toBeNull();
  await press("Docs");
  expect(field().value).toBe("~/docs");
  await press("C:");
  expect(field().value).toBe("/mnt/c");
  expect(button("Users")).toBeTruthy();
  await press("Home");
  expect(field().value).toBe("");
});

test("the arrows browse the list", async () => {
  await open();
  field().focus();
  await key("ArrowDown");
  expect(focused()).toBe("Art");
  await key("ArrowDown");
  await key("ArrowDown");
  expect(focused()).toBe("Docs");
  await key("ArrowRight");
  expect([field().value, focused()]).toEqual(["~/docs", "Guides"]);
  await key("ArrowDown");
  await key("ArrowRight");
  // Nothing in it: the list itself keeps the keyboard, to go back up.
  expect(field().value).toBe("~/docs/old");
  expect(document.activeElement).toBe(list());
  await key("ArrowLeft");
  expect([field().value, focused()]).toEqual(["~/docs", "Old"]);
  await key("ArrowUp");
  await key("ArrowUp");
  expect(document.activeElement).toBe(field());
});

test("typing lists what completes the path", async () => {
  await open();
  await type("~/docs/My");
  expect(api.listFolders).toHaveBeenLastCalledWith("~/docs/My");
  expect(screen.getByText("No folder starts with this name.")).toBeTruthy();
  await type("~/docs/old");
  expect(screen.getByText("No folders inside this one.")).toBeTruthy();
});

test("only the last listing counts", async () => {
  await open();
  let late: (folders: Folders) => void = () => undefined;
  vi.mocked(api.listFolders).mockReturnValueOnce(new Promise((resolve) => (late = resolve)));
  await type("slow");
  await type("~/docs");
  await act(async () => late(makeFolders({ folders: [{ name: "Late", path: "~/late" }] })));
  expect(screen.queryByRole("button", { name: "Late" })).toBeNull();
  expect(button("Guides")).toBeTruthy();
});

test("a path that leads nowhere says why, and the places are still there", async () => {
  await open("~/docs");
  await type("/etc");
  expect(screen.getByText("Cannot read folders.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "New folder" })).toBeNull();
  expect(button("Home").getAttribute("aria-current")).toBeNull();
  await press("C:");
  expect(button("Users")).toBeTruthy();
});

test("a last folder that is gone leads back to home", async () => {
  await open("~/gone");
  await press("Back to home");
  expect(field().value).toBe("");
  expect(button("Docs")).toBeTruthy();
});

test("a new folder is made where one is, then it is the one picked", async () => {
  const made = { name: "My shop", path: "~/docs/My shop" };
  vi.mocked(api.makeFolder).mockResolvedValue(makeFolders({ path: made.path, parent: "~/docs", trail: [docs, made] }));
  const { onStart } = await open("~/docs");
  await press("New folder");
  fireEvent.change(screen.getByLabelText("New folder name"), { target: { value: "My shop" } });
  await key("Enter");
  expect(api.makeFolder).toHaveBeenCalledWith("~/docs", "My shop");
  expect(field().value).toBe("~/docs/My shop");
  expect(button("My shop")).toBeTruthy();
  expect(onStart).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(field());
});

test("the name that was typed is proposed for a new folder", async () => {
  vi.mocked(api.makeFolder).mockResolvedValue(makeFolders({ path: "~/docs/My" }));
  await open();
  await type("~/docs/My");
  await press("New folder");
  await key("Enter");
  expect(api.makeFolder).toHaveBeenCalledWith("~/docs", "My");
});

test("a new folder that is refused says why under its name, which stays", async () => {
  vi.mocked(api.makeFolder).mockRejectedValue(new Error("old is already there"));
  await open("~/docs");
  await press("New folder");
  const name = screen.getByLabelText("New folder name");
  fireEvent.change(name, { target: { value: "old" } });
  await key("Enter");
  expect(screen.getByRole("alert").textContent).toBe("old is already there");
  expect(document.activeElement).toBe(name);
});

test("leaving the name of a new folder makes nothing", async () => {
  await open("~/docs");
  for (const leave of [() => key("Escape"), () => act(async () => screen.getByLabelText("New folder name").blur())]) {
    await press("New folder");
    fireEvent.change(screen.getByLabelText("New folder name"), { target: { value: "shop" } });
    await leave();
    expect(screen.queryByLabelText("New folder name")).toBeNull();
  }
  expect(api.makeFolder).not.toHaveBeenCalled();
});

test("it starts in the trimmed folder, and shows a failure", async () => {
  const onStart = vi.fn<(folder: string) => Promise<unknown>>().mockRejectedValue(new Error("Could not start."));
  await open("~/docs", onStart);
  await type(" ~/docs ");
  await press("Start");
  expect(screen.getByRole("alert").textContent).toBe("Could not start.");
  expect(onStart).toHaveBeenCalledWith("~/docs");
});

test("Cancel closes without starting", async () => {
  const { onStart, onClose } = await open();
  await press("Cancel");
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(onStart).not.toHaveBeenCalled();
});
