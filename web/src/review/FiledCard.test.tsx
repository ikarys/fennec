import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { getFiled } from "../api/client";
import type { Filed } from "../api/types";
import { RunContext } from "../ui/CodeBlock";
import { FiledCard } from "./FiledCard";

vi.mock("../api/client", () => ({ getFiled: vi.fn() }));

const filed: Filed = {
  id: "2027", title: "feat: a", place: "abc on main", push: "git push", can_undo: true, undone: false,
  tree: [{ name: "a.py", path: "a.py", kind: "modified", added: 1, removed: 1, seen: null, lost: false, files: 1, folded: false, children: [] }],
};
const press = (name: string) => act(async () => fireEvent.click(screen.getByRole("button", { name })));

test("what went in the folder is read again, sent away or taken back", async () => {
  vi.mocked(getFiled).mockResolvedValue("@@ -1 +1 @@\n-one\n+two\n");
  const undo = vi.fn<() => Promise<void>>().mockResolvedValue(undefined);
  const run = vi.fn<(text: string) => Promise<void>>().mockResolvedValue(undefined);
  render(<RunContext value={run}><FiledCard id="c_0a" filed={filed} onUndo={undo} /></RunContext>);
  await press("a.py");
  expect(getFiled).toHaveBeenCalledWith("c_0a", "a.py", "2027");
  expect(screen.getByText("+two")).toBeTruthy();
  await press("Push");
  expect(run).toHaveBeenCalledWith("git push");
  await press("Take back");
  expect(undo).toHaveBeenCalled();
});

test("nothing is offered on what was taken back, nor a push without a terminal", () => {
  const { rerender } = render(<FiledCard id="c_0a" filed={{ ...filed, can_undo: false }} onUndo={async () => undefined} />);
  expect(screen.queryByRole("button", { name: "Push" })).toBeNull();
  rerender(<FiledCard id="c_0a" filed={{ ...filed, can_undo: false, undone: true, push: "" }} onUndo={async () => undefined} />);
  expect(screen.getByText("Taken back")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Take back" })).toBeNull();
});
