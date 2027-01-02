import { expect, test, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import type { TreeNode } from "../api/types";
import { FileTree } from "./FileTree";
import type { Selection } from "./selection";

const fileA: TreeNode = {
  name: "a.ts",
  path: "src/a.ts",
  kind: "added",
  added: 3,
  removed: 0,
  seen: null,
  lost: false,
  files: 1,
  folded: true,
  children: [],
};

const fileB: TreeNode = {
  name: "b.ts",
  path: "src/b.ts",
  kind: "modified",
  added: 1,
  removed: 1,
  seen: null,
  lost: false,
  files: 1,
  folded: true,
  children: [],
};

const fileC: TreeNode = {
  name: "c.ts",
  path: "src/c.ts",
  kind: "deleted",
  added: 0,
  removed: 2,
  seen: null,
  lost: false,
  files: 1,
  folded: true,
  children: [],
};

const folder: TreeNode = {
  name: "src",
  path: "src",
  kind: null,
  added: 4,
  removed: 3,
  seen: null,
  lost: false,
  files: 3,
  folded: false,
  children: [fileA, fileB, fileC],
};

function renderTree(
  out: Selection = new Set(),
  onChange: (out: Selection) => void = () => undefined,
  disabled = false,
) {
  return render(
    <FileTree
      nodes={[folder]}
      choice={{ out, onChange, disabled }}
      renderFile={(path) => <p>{`Detail for ${path}`}</p>}
    />,
  );
}

test("shows names, kind letters, and non-zero changes", () => {
  renderTree();
  expect(screen.getByText("a.ts")).toBeTruthy();
  expect(screen.getByTitle("Added").textContent).toBe("A");
  expect(screen.getByTitle("Modified").textContent).toBe("M");
  expect(screen.getByTitle("Deleted").textContent).toBe("D");
  expect(screen.getByText("+3")).toBeTruthy();
  expect(screen.getByText("-2")).toBeTruthy();
  expect(screen.queryByText("+0")).toBeNull();
  expect(screen.queryByText("-0")).toBeNull();
});

test("folder checkbox is checked when all files are selected", () => {
  renderTree();
  const checkbox = screen.getByLabelText("src") as HTMLInputElement;
  expect(checkbox.checked).toBe(true);
  expect(checkbox.indeterminate).toBe(false);
  expect(screen.getByText("3/3")).toBeTruthy();
});

test("folder checkbox is indeterminate when some files are out", () => {
  renderTree(new Set(["src/a.ts"]));
  const checkbox = screen.getByLabelText("src") as HTMLInputElement;
  expect(checkbox.checked).toBe(false);
  expect(checkbox.indeterminate).toBe(true);
  expect(screen.getByText("2/3")).toBeTruthy();
  expect((screen.getByLabelText("src/a.ts") as HTMLInputElement).checked).toBe(
    false,
  );
  expect((screen.getByLabelText("src/b.ts") as HTMLInputElement).checked).toBe(
    true,
  );
});

test("folder checkbox leaves every file out when all are selected", () => {
  const onChange = vi.fn();
  renderTree(new Set(), onChange);
  fireEvent.click(screen.getByLabelText("src"));
  const next = onChange.mock.calls[0]?.[0] as Selection;
  expect(next.has("src/a.ts")).toBe(true);
  expect(next.has("src/b.ts")).toBe(true);
  expect(next.has("src/c.ts")).toBe(true);
});

test("folder checkbox brings every file back when some are out", () => {
  const onChange = vi.fn();
  renderTree(new Set(["src/a.ts"]), onChange);
  fireEvent.click(screen.getByLabelText("src"));
  const next = onChange.mock.calls[0]?.[0] as Selection;
  expect(next.has("src/a.ts")).toBe(false);
  expect(next.has("src/b.ts")).toBe(false);
  expect(next.has("src/c.ts")).toBe(false);
});

test("file checkbox toggles only that file", () => {
  const onChange = vi.fn();
  renderTree(new Set(), onChange);
  fireEvent.click(screen.getByLabelText("src/b.ts"));
  const next = onChange.mock.calls[0]?.[0] as Selection;
  expect(next.has("src/b.ts")).toBe(true);
  expect(next.has("src/a.ts")).toBe(false);
});

test("chevron folds and unfolds a folder", () => {
  renderTree();
  const chevron = screen.getByRole("button", { name: "Toggle src" });
  expect(chevron.getAttribute("aria-expanded")).toBe("true");
  fireEvent.click(chevron);
  expect(chevron.getAttribute("aria-expanded")).toBe("false");
  expect(screen.queryByText("b.ts")).toBeNull();
  fireEvent.click(chevron);
  expect(screen.getByText("b.ts")).toBeTruthy();
});

test("file name button opens and closes its detail", () => {
  renderTree();
  const button = screen.getByRole("button", { name: "a.ts" });
  expect(button.getAttribute("aria-expanded")).toBe("false");
  expect(screen.queryByText("Detail for src/a.ts")).toBeNull();
  fireEvent.click(button);
  expect(button.getAttribute("aria-expanded")).toBe("true");
  expect(screen.getByText("Detail for src/a.ts")).toBeTruthy();
  fireEvent.click(button);
  expect(screen.queryByText("Detail for src/a.ts")).toBeNull();
});

test("disabled disables checkboxes but opening still works", () => {
  renderTree(new Set(), vi.fn(), true);
  expect((screen.getByLabelText("src/a.ts") as HTMLInputElement).disabled).toBe(
    true,
  );
  expect((screen.getByLabelText("src") as HTMLInputElement).disabled).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "a.ts" }));
  expect(screen.getByText("Detail for src/a.ts")).toBeTruthy();
});

test("a file that changed since it was read says so", () => {
  render(<FileTree nodes={[{ ...fileA, seen: "read" }, { ...fileB, seen: "changed" }, fileC]} choice={{ out: new Set(), onChange: () => undefined }} renderFile={() => null} />);
  expect(screen.getAllByText("New changes")).toHaveLength(1);
});

test("a folder can start folded, and opens", () => {
  render(<FileTree nodes={[{ ...folder, name: "Ignored by git", path: "", folded: true }]} choice={{ out: new Set(), onChange: () => undefined }} renderFile={() => null} />);
  expect(screen.queryByText("a.ts")).toBeNull();
  fireEvent.click(screen.getByLabelText("Toggle Ignored by git"));
  expect(screen.getByText("a.ts")).toBeTruthy();
});

test("files that are only shown have nothing to choose", () => {
  render(<FileTree nodes={[folder]} renderFile={(path) => <p>{`Detail for ${path}`}</p>} />);
  expect(screen.queryByRole("checkbox")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "a.ts" }));
  expect(screen.getByText("Detail for src/a.ts")).toBeTruthy();
});

test("a few short files start open, and all of them open or close at once", async () => {
  render(<FileTree nodes={[{ ...fileA, folded: false }, fileB]} renderFile={(path) => <p>{`Detail for ${path}`}</p>} />);
  expect(screen.getAllByText(/^Detail for/)).toHaveLength(1);
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Close all" })));
  expect(screen.queryAllByText(/^Detail for/)).toHaveLength(0);
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Open all" })));
  expect(screen.getAllByText(/^Detail for/)).toHaveLength(2);
});
