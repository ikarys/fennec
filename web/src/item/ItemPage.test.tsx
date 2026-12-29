import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { Item, Message, Progress, Report, Task } from "../api/types";
import { makeItem } from "../testing-items";
import { ItemPage } from "./ItemPage";
import type { ItemPageProps } from "./ItemPage";

const task = (id: string, status: Task["status"]): Task => ({ id, title: `Task ${id}`, proof: `Proof ${id}`, summary: "", status });
const progress: Progress = { marks: ["done", "now"], text: "Task 2 of 2", tasks: [task("a", "done"), task("b", "doing")], current: 1, under_way: true };
const report: Report = {
  heading: "It is finished", options: [], picture: "", done: ["Made it"],
  proof: [{ trust: "verified", label: "Verified by Fennec", text: "Tests pass", command: "just test" }],
  evidence_label: "Evidence", evidence: "", went_wrong: false, removed: [], choices_label: "", choices: [], list_changes: [],
};
const said = (role: Message["role"], text: string): Message => ({ role, text, steps: [], at: 1 });
const show = (changes: Partial<Item>) => {
  const doing = vi.fn<ItemPageProps["act"]>().mockResolvedValue(undefined);
  const page = render(<ItemPage item={makeItem(changes)} act={doing} accept={async () => undefined} />);
  return { act: doing, text: () => page.container.textContent ?? "" };
};
const press = (name: RegExp) => act(async () => fireEvent.click(screen.getByRole("button", { name })));

test("a plan is approved or put off", async () => {
  const frame = { goal: "A **site**", proof: "It opens", check: "just test", limits: ["No push"], tasks: [task("a", "todo")] };
  const page = show({ phase: "ready", sheet: { kind: "plan", frame, proves_nothing: true } });
  expect(page.text()).toContain("proves nothing");
  await press(/Go/);
  await press(/Drop the plan/);
  expect(page.act.mock.calls.map(([action]) => action)).toEqual(["start", "cancel"]);
});

test("a work shows its current task", () => {
  const page = show({ sheet: { kind: "work", progress, now: { title: "Task b", gives: "", step: "Running the tests" }, started: 1 } });
  expect(page.text()).toContain("Running the tests");
  expect(document.querySelector('[aria-current="step"]')?.textContent).toContain("Task b");
});

test("a blocked work asks its question once, and the answer goes back to it", async () => {
  const asks = { ...report, heading: "Which colour?", options: [{ label: "Red", why: "Warm" }], proof: [] };
  const page = show({ sheet: { kind: "report", progress, report: asks, started: 1, ended: 2 } });
  expect(page.text().split("Which colour?")).toHaveLength(2);
  fireEvent.click(screen.getByRole("radio", { name: /Red/ }));
  await press(/Submit/);
  expect(page.act).toHaveBeenCalledWith("messages", { text: "Red" });
});

test("questions come first, and are answered together", async () => {
  const page = show({ questions: [{ tag: "Name", q: "Which name?", why: "", options: [], picture: "" }] });
  fireEvent.change(screen.getByRole("textbox", { name: "Which name?" }), { target: { value: "Fennec" } });
  await press(/Submit/);
  expect(page.act).toHaveBeenCalledWith("answers", { answers: ["Fennec"] });
});

test("a report already talked past sits in the log, after what came before it", () => {
  const messages = [said("user", "Do it"), said("agent", "Done"), said("user", "Thanks")];
  const text = show({ sheet: { kind: "report", progress, report, started: 1, ended: 2 }, sheet_at: 2, messages }).text();
  const at = ["Thanks", "It is finished", "Done", "Do it"].map((word) => text.indexOf(word));
  expect(at).toEqual(at.toSorted((a, b) => a - b));
  expect(at).not.toContain(-1);
});

test("a loss that could not be checked is said", () => {
  expect(show({ sheet: { kind: "report", progress, report: { ...report, removed: null }, started: 1, ended: 2 } }).text()).toContain(
    "could not check",
  );
});
