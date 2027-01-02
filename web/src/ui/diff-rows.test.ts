import { expect, test } from "vitest";
import { rowsOf } from "./diff-rows";

test("each line has its number on both sides, and keeps what it starts with", () => {
  const rows = rowsOf("--- base/a\n+++ work/a\n@@ -3,3 +3,3 @@\n same\n-- old\n++ new\n\\ No newline at end of file\n@@ -9 +9,2 @@\n+x\n");
  expect(rows.map(({ kind, text, before, after }) => [kind, text, before, after])).toEqual([
    ["where", "@@ -3,3 +3,3 @@", null, null],
    ["same", "same", 3, 3],
    ["gone", "- old", 4, null],
    ["new", "+ new", null, 4],
    ["same", "\\ No newline at end of file", null, null],
    ["where", "@@ -9 +9,2 @@", null, null],
    ["new", "x", null, 9],
  ]);
  expect(rowsOf("Binary file")).toEqual([{ kind: "same", text: "Binary file", before: null, after: null }]);
});
