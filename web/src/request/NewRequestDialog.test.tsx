import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { listFolders } from "../api/client";
import type { Folders } from "../api/types";
import { NewRequestDialog } from "./NewRequestDialog";

vi.mock("../api/client", () => ({ listFolders: vi.fn() }));

const mockedListFolders = vi.mocked(listFolders);

/** A promise the test resolves or rejects by hand. */
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

/** Lets pending promises settle. */
async function flush(): Promise<void> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 0);
  });
}

/** Renders the dialog with default callbacks. */
function renderDialog(options: {
  initial?: string;
  onStart?: (folder: string) => Promise<unknown>;
  onClose?: () => void;
} = {}) {
  const onStart =
    options.onStart ?? vi.fn<(folder: string) => Promise<unknown>>().mockResolvedValue(undefined);
  const onClose = options.onClose ?? vi.fn<() => void>();
  render(<NewRequestDialog initial={options.initial ?? ""} onStart={onStart} onClose={onClose} />);
  return { onStart, onClose };
}

test("shows the initial folder and lists its folders", async () => {
  mockedListFolders.mockReset();
  mockedListFolders.mockResolvedValue({
    path: "docs",
    parent: "",
    exact: true,
    folders: [{ name: "Guides", path: "docs/guides" }],
  });
  renderDialog({ initial: "docs" });
  const input = screen.getByLabelText("Folder to work in") as HTMLInputElement;
  expect(input.value).toBe("docs");
  expect(input.placeholder).toBe("Pick a folder below or type its path");
  expect(await screen.findByRole("button", { name: "Guides" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Up to home" })).toBeTruthy();
  expect(mockedListFolders).toHaveBeenCalledWith("docs");
});

test("picking a folder writes its path and lists it", async () => {
  mockedListFolders.mockReset();
  mockedListFolders
    .mockResolvedValueOnce({
      path: "",
      parent: null,
      exact: true,
      folders: [{ name: "Docs", path: "docs" }],
    })
    .mockResolvedValueOnce({
      path: "docs",
      parent: "",
      exact: true,
      folders: [{ name: "Guides", path: "docs/guides" }],
    });
  renderDialog();
  fireEvent.click(await screen.findByRole("button", { name: "Docs" }));
  expect(await screen.findByRole("button", { name: "Guides" })).toBeTruthy();
  expect((screen.getByLabelText("Folder to work in") as HTMLInputElement).value).toBe("docs");
  expect(mockedListFolders).toHaveBeenLastCalledWith("docs");
});

test("the up button goes to the parent folder", async () => {
  mockedListFolders.mockReset();
  mockedListFolders
    .mockResolvedValueOnce({ path: "~/docs/guides", parent: "~/docs", exact: true, folders: [] })
    .mockResolvedValueOnce({
      path: "~/docs",
      parent: "",
      exact: true,
      folders: [{ name: "Guides", path: "~/docs/guides" }],
    });
  renderDialog({ initial: "~/docs/guides" });
  fireEvent.click(await screen.findByRole("button", { name: "Up to ~/docs" }));
  expect(await screen.findByRole("button", { name: "Guides" })).toBeTruthy();
  expect((screen.getByLabelText("Folder to work in") as HTMLInputElement).value).toBe("~/docs");
});

test("typing lists folders for the typed path", async () => {
  mockedListFolders.mockReset();
  mockedListFolders
    .mockResolvedValueOnce({ path: "", parent: null, exact: true, folders: [] })
    .mockResolvedValueOnce({
      path: "do",
      parent: null,
      exact: false,
      folders: [{ name: "Docs", path: "docs" }],
    });
  renderDialog();
  fireEvent.change(screen.getByLabelText("Folder to work in"), { target: { value: "do" } });
  expect(await screen.findByRole("button", { name: "Docs" })).toBeTruthy();
  expect(mockedListFolders).toHaveBeenLastCalledWith("do");
});

test("only the last listing counts", async () => {
  mockedListFolders.mockReset();
  const first = deferred<Folders>();
  const second = deferred<Folders>();
  mockedListFolders.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
  renderDialog();
  fireEvent.change(screen.getByLabelText("Folder to work in"), { target: { value: "b" } });
  second.resolve({
    path: "b",
    parent: "",
    exact: false,
    folders: [{ name: "Bee", path: "b/bee" }],
  });
  expect(await screen.findByRole("button", { name: "Bee" })).toBeTruthy();
  first.resolve({
    path: "",
    parent: null,
    exact: true,
    folders: [{ name: "Aye", path: "aye" }],
  });
  await flush();
  expect(screen.queryByRole("button", { name: "Aye" })).toBeNull();
  expect(screen.getByRole("button", { name: "Bee" })).toBeTruthy();
});

test("shows the empty message for an exact folder", async () => {
  mockedListFolders.mockReset();
  mockedListFolders.mockResolvedValue({ path: "docs", parent: "", exact: true, folders: [] });
  renderDialog({ initial: "docs" });
  expect(await screen.findByText("No folders inside this one.")).toBeTruthy();
});

test("shows the empty message for a partial name", async () => {
  mockedListFolders.mockReset();
  mockedListFolders.mockResolvedValue({ path: "do", parent: null, exact: false, folders: [] });
  renderDialog({ initial: "do" });
  expect(await screen.findByText("No folder starts with this name.")).toBeTruthy();
});

test("shows the reading failure and goes back to home", async () => {
  mockedListFolders.mockReset();
  mockedListFolders
    .mockRejectedValueOnce(new Error("Cannot read folders."))
    .mockResolvedValueOnce({
      path: "",
      parent: null,
      exact: true,
      folders: [{ name: "Docs", path: "docs" }],
    });
  renderDialog({ initial: "docs" });
  expect(await screen.findByText("Cannot read folders.")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Back to home" }));
  expect(await screen.findByRole("button", { name: "Docs" })).toBeTruthy();
  expect((screen.getByLabelText("Folder to work in") as HTMLInputElement).value).toBe("");
});

test("starts with the trimmed folder and shows a failure", async () => {
  mockedListFolders.mockReset();
  mockedListFolders.mockResolvedValue({ path: " docs ", parent: null, exact: true, folders: [] });
  const onStart = vi
    .fn<(folder: string) => Promise<unknown>>()
    .mockRejectedValue(new Error("Could not start."));
  renderDialog({ initial: " docs ", onStart });
  fireEvent.click(screen.getByRole("button", { name: "Start" }));
  expect((await screen.findByRole("alert")).textContent).toBe("Could not start.");
  expect(onStart).toHaveBeenCalledWith("docs");
});

test("Enter in the input starts", async () => {
  mockedListFolders.mockReset();
  mockedListFolders.mockResolvedValue({ path: "", parent: null, exact: true, folders: [] });
  const onStart = vi.fn<(folder: string) => Promise<unknown>>().mockResolvedValue(undefined);
  renderDialog({ onStart });
  fireEvent.keyDown(screen.getByLabelText("Folder to work in"), { key: "Enter" });
  await vi.waitFor(() => expect(onStart).toHaveBeenCalledTimes(1));
  expect(onStart).toHaveBeenCalledWith("");
});

test("Cancel closes without starting", () => {
  mockedListFolders.mockReset();
  mockedListFolders.mockResolvedValue({ path: "", parent: null, exact: true, folders: [] });
  const onClose = vi.fn<() => void>();
  const onStart = vi.fn<(folder: string) => Promise<unknown>>().mockResolvedValue(undefined);
  renderDialog({ onClose, onStart });
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(onStart).not.toHaveBeenCalled();
});

test("shows the hint under the list", async () => {
  mockedListFolders.mockReset();
  mockedListFolders.mockResolvedValue({ path: "", parent: null, exact: true, folders: [] });
  renderDialog();
  expect(
    screen.getByText(
      "It gets a private copy. Your files change only when you accept. Leave empty to start from nothing.",
    ),
  ).toBeTruthy();
  expect(screen.getByRole("group", { name: "Folders" })).toBeTruthy();
});