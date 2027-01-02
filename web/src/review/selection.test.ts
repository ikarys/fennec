import { expect, test } from "vitest";
import type { TreeNode } from "../api/types";
import { leaves, selectedCount, toggle } from "./selection";
import type { Selection } from "./selection";

function makeFile(path: string): TreeNode {
  return {
    name: path.split("/").at(-1) ?? path,
    path,
    kind: "modified",
    added: 1,
    removed: 1,
    seen: null,
    lost: false,
    files: 1,
    folded: false,
    children: [],
  };
}

function makeFolder(path: string, children: TreeNode[]): TreeNode {
  return {
    name: path.split("/").at(-1) ?? path,
    path,
    kind: null,
    added: 0,
    removed: 0,
    seen: null,
    lost: false,
    files: children.reduce(
      (total, child) => total + (child.kind === null ? child.files : 1),
      0,
    ),
    folded: false,
    children,
  };
}

test("leaves returns a file itself", () => {
  expect(leaves(makeFile("src/a.ts"))).toEqual(["src/a.ts"]);
});

test("leaves collects nested files in order", () => {
  const folder = makeFolder("src", [
    makeFile("src/a.ts"),
    makeFolder("src/nested", [makeFile("src/nested/b.ts")]),
  ]);
  expect(leaves(folder)).toEqual(["src/a.ts", "src/nested/b.ts"]);
});

test("leaves returns no paths for an empty folder", () => {
  expect(leaves(makeFolder("src", []))).toEqual([]);
});

test("selectedCount counts every file by default", () => {
  const folder = makeFolder("src", [makeFile("src/a.ts"), makeFile("src/b.ts")]);
  expect(selectedCount(folder, new Set())).toBe(2);
});

test("selectedCount skips paths in out", () => {
  const folder = makeFolder("src", [makeFile("src/a.ts"), makeFile("src/b.ts")]);
  expect(selectedCount(folder, new Set(["src/a.ts"]))).toBe(1);
});

test("toggle leaves a selected file out", () => {
  const next = toggle(makeFile("src/a.ts"), new Set());
  expect(next.has("src/a.ts")).toBe(true);
});

test("toggle brings an out file back", () => {
  const next = toggle(makeFile("src/a.ts"), new Set(["src/a.ts"]));
  expect(next.has("src/a.ts")).toBe(false);
});

test("toggle leaves every file of a folder out when all are selected", () => {
  const folder = makeFolder("src", [makeFile("src/a.ts"), makeFile("src/b.ts")]);
  const next = toggle(folder, new Set());
  expect(next.has("src/a.ts")).toBe(true);
  expect(next.has("src/b.ts")).toBe(true);
});

test("toggle brings every file back when some are out", () => {
  const folder = makeFolder("src", [makeFile("src/a.ts"), makeFile("src/b.ts")]);
  const next = toggle(folder, new Set(["src/a.ts", "src/b.ts"]));
  expect(next.has("src/a.ts")).toBe(false);
  expect(next.has("src/b.ts")).toBe(false);
});

test("toggle keeps unrelated out paths and does not mutate the original", () => {
  const out: Selection = new Set(["other.ts"]);
  const next = toggle(makeFile("src/a.ts"), out);
  expect(next).not.toBe(out);
  expect(next.has("other.ts")).toBe(true);
  expect(next.has("src/a.ts")).toBe(true);
  expect(out.has("src/a.ts")).toBe(false);
});
