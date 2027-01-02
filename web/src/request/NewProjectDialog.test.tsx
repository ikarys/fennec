import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/client";
import type { Folders } from "../api/types";
import { makeFolders } from "../testing-items";
import { NewProjectDialog } from "./NewProjectDialog";

vi.mock("../api/client");

const docs = { name: "Docs", path: "~/docs" };

/** What the server says of each path. */
const home: Record<string, Folders> = {
  "": makeFolders({ folders: [docs] }),
  "~/docs": makeFolders({ path: "~/docs", parent: "", trail: [docs], folders: [] }),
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

/** Opens the dialog on a parent, and waits for its list. */
async function open(initial = "", onUse = vi.fn<(folder: string) => Promise<unknown>>().mockResolvedValue(undefined)) {
  const onClose = vi.fn<() => void>();
  await act(async () => void render(<NewProjectDialog initial={initial} onUse={onUse} onClose={onClose} />));
  return { onUse, onClose };
}

const name = (): HTMLInputElement => screen.getByLabelText("Project name");
const press = (label: string): Promise<void> => act(async () => void fireEvent.click(screen.getByRole("button", { name: label })));

test("a named project is made inside the parent, and starts there", async () => {
  const made = { name: "My shop", path: "~/docs/My shop" };
  vi.mocked(api.makeFolder).mockResolvedValue(makeFolders({ path: made.path, parent: "~/docs", trail: [docs, made] }));
  const { onUse } = await open("~/docs");
  fireEvent.change(name(), { target: { value: "  My shop  " } });
  await press("Create and start");
  expect(api.makeFolder).toHaveBeenCalledWith("~/docs", "My shop");
  expect(onUse).toHaveBeenCalledWith("~/docs/My shop");
});

test("an empty name makes nothing, and says why", async () => {
  const { onUse } = await open("~/docs");
  await press("Create and start");
  expect(screen.getByRole("alert").textContent).toBe("Give it a name");
  expect(api.makeFolder).not.toHaveBeenCalled();
  expect(onUse).not.toHaveBeenCalled();
});

test("Enter on the parent moves to the name", async () => {
  await open("~/docs");
  const field = screen.getByLabelText("Parent folder");
  field.focus();
  await act(async () => void fireEvent.keyDown(field, { key: "Enter" }));
  expect(document.activeElement).toBe(name());
});

test("a project that is refused says why, and the name stays", async () => {
  vi.mocked(api.makeFolder).mockRejectedValue(new Error("old is already there"));
  const { onUse } = await open("~/docs");
  fireEvent.change(name(), { target: { value: "old" } });
  await press("Create and start");
  expect(screen.getByRole("alert").textContent).toBe("old is already there");
  expect(name().value).toBe("old");
  expect(document.activeElement).toBe(name());
  expect(onUse).not.toHaveBeenCalled();
});

test("Cancel closes without making anything", async () => {
  const { onUse, onClose } = await open("~/docs");
  fireEvent.change(name(), { target: { value: "shop" } });
  await press("Cancel");
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(api.makeFolder).not.toHaveBeenCalled();
  expect(onUse).not.toHaveBeenCalled();
});
