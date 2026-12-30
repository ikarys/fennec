import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { Approval, Item, Message, Part, Progress, Report, Tab, Task } from "../api/types";
import { makeItem, makePage } from "../testing-items";
import { ItemPage } from "./ItemPage";
import type { ItemPageProps } from "./ItemPage";

const task = (id: string, status: Task["status"]): Task => ({ id, title: `Task ${id}`, proof: `Proof ${id}`, summary: "", status });
const progress: Progress = { marks: ["done", "now"], text: "Task 2 of 2", tasks: [task("a", "done"), task("b", "doing")], current: 1, under_way: true };
const report: Report = {
  heading: "It is finished", options: [], picture: "", done: ["Made it"],
  proof: [{ trust: "verified", label: "Verified by Fennec", text: "Tests pass", command: "just test" }],
  evidence_label: "Evidence", evidence: "", went_wrong: false, removed: [], choices_label: "", choices: [], list_changes: [],
};
const said = (role: Message["role"], text: string): Message => ({ role, text, steps: [], at: 1, failed: false, offers: [] });
const tab = (part: Part, label: string, count: number | null = null): Tab => ({ part, label, count });
const LOG = tab("log", "Log");
/** The page of a conversation; with a sheet, that is what opens. */
const show = (changes: Partial<Item>) => {
  const doing = vi.fn<ItemPageProps["act"]>().mockResolvedValue(true);
  const begin = vi.fn<ItemPageProps["begin"]>().mockResolvedValue(undefined);
  const page = (more: Partial<Item>) => {
    const parts: Partial<Item> = more.sheet ? { tabs: [tab("now", "Now"), LOG], front: "now" } : {};
    return <ItemPage item={makeItem({ ...parts, ...more })} model={null} act={doing} fork={async () => undefined} accept={async () => undefined} begin={begin} />;
  };
  const shown = render(page(changes));
  return {
    act: doing,
    begin,
    text: () => shown.container.textContent ?? "",
    change: (more: Partial<Item>) => shown.rerender(page({ ...changes, ...more })),
  };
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

const approval: Approval = {
  place: { folder: "~/shop", git: { branch: "main", refusal: "" } },
  tree: [{ name: "a.py", path: "a.py", kind: "added", added: 1, removed: 0, files: 1, children: [] }],
  count: 1, open: true, later: false, unproved: false, analysis: "", message: "feat: a", auto_commit: false,
};
const result = { kind: "report", progress, report, started: 1, ended: 2 } as const;
const decided: Partial<Item> = {
  phase: "done", sheet: result, approval,
  tabs: [tab("now", "Result"), tab("files", "Files", 1), tab("tasks", "Tasks", 2), LOG],
};

test("a result is decided right under it, its files are one tab away", async () => {
  const page = show(decided);
  expect(page.text()).toContain("It is finished");
  expect(screen.queryByRole("checkbox", { name: "a.py" })).toBeNull();
  fireEvent.change(screen.getByRole("textbox", { name: "Commit message" }), { target: { value: "feat: mine" } });
  await press(/See what changed/);
  fireEvent.click(screen.getByRole("checkbox", { name: "a.py" }));
  await press(/^Result/);
  // What was prepared in a part is still there in the other.
  expect(page.text()).toContain("0 selected of 1");
  expect(screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Commit message" }).value).toBe("feat: mine");
});

test("a new phase puts what matters then in front", async () => {
  const page = show(decided);
  await press(/^Tasks/);
  expect(page.text()).toContain("Proof b");
  page.change({ updated: 2 });
  expect(page.text()).toContain("Proof b");
  page.change({ phase: "blocked" });
  expect(page.text()).toContain("It is finished");
});

test("a talk shows what was said in its order, and nothing to choose", () => {
  const page = show({ messages: [said("user", "Do it"), said("agent", "Done"), said("user", "Thanks")] });
  const at = ["Do it", "Done", "Thanks"].map((word) => page.text().indexOf(word));
  expect(at).toEqual(at.toSorted((a, b) => a - b));
  expect(at).not.toContain(-1);
  expect(screen.queryByRole("navigation")).toBeNull();
});

test("an answer is said away from the log, and leads to it", async () => {
  const messages = [said("agent", "It is blue.\n\nAnything else?")];
  const page = show({ messages, reply: "It is blue.", tabs: [tab("preview", "Preview", 1), LOG], pages: [makePage("a.html")] });
  expect(screen.queryByTitle("Read it in the log")).toBeNull();
  await press(/^Preview/);
  expect(page.text()).not.toContain("Anything else?");
  expect(page.text()).toContain("It is blue.");
  await press(/^Read$/);
  expect(page.text()).toContain("Anything else?");
});

test("a file the agent speaks of opens in the preview, even when nothing is listed", async () => {
  show({ messages: [said("agent", "See [the page](old.html).")] });
  await press(/the page/);
  expect(screen.getByTitle("Page made by the agent").getAttribute("src")).toBe("http://0a.localhost/old.html");
});

test("a loss that could not be checked is said", () => {
  expect(show({ sheet: { kind: "report", progress, report: { ...report, removed: null }, started: 1, ended: 2 } }).text()).toContain(
    "could not check",
  );
});

const waiting: Partial<Item> = {
  tabs: [tab("now", "Request")], front: "now",
  prepared: { request: "Add a card", knows: ["Euros", "No push"], from: "c_1", from_title: "The shop" },
};

test("a prepared session starts with the request as it was last written", async () => {
  const page = show(waiting);
  let saved = (_: boolean): void => undefined;
  page.act.mockImplementationOnce(() => new Promise((done) => (saved = done)));
  const field = screen.getByRole("textbox", { name: "Request" });
  fireEvent.change(field, { target: { value: "Add a card, no points" } });
  fireEvent.blur(field);
  await press(/^Start/);
  expect(page.act.mock.calls).toEqual([["prepared", { request: "Add a card, no points", knows: ["Euros", "No push"] }]]);
  await act(async () => saved(true));
  expect(page.act).toHaveBeenLastCalledWith("start");
});

test("a request that could not be kept does not start, and is sent again at the next try", async () => {
  const page = show(waiting);
  page.act.mockResolvedValue(false);
  const field = screen.getByRole("textbox", { name: "Request" });
  fireEvent.change(field, { target: { value: "x" } });
  fireEvent.blur(field);
  await press(/^Start/);
  expect(page.act).not.toHaveBeenCalledWith("start");
  page.act.mockResolvedValue(true);
  await press(/^Start/);
  expect(page.act.mock.calls.slice(-2)).toEqual([["prepared", { request: "x", knows: ["Euros", "No push"] }], ["start"]]);
});

test("the request of a prepared session is kept when the page goes away under it", async () => {
  const page = show(waiting);
  fireEvent.change(screen.getByRole("textbox", { name: "Request" }), { target: { value: "x" } });
  await act(async () => cleanup());
  expect(page.act.mock.calls).toEqual([["prepared", { request: "x", knows: ["Euros", "No push"] }]]);
});

test("what a prepared session knows can be left out, and the session removed", async () => {
  const page = show(waiting);
  await press(/Leave out: Euros/);
  expect(page.act).toHaveBeenCalledWith("prepared", { request: "Add a card", knows: ["No push"] });
  page.act.mockResolvedValue(true);
  await press(/Remove/);
  expect(page.act).toHaveBeenLastCalledWith("remove");
  expect(window.location.hash).toBe("#c_1");
});

test("the session that prepared another one offers to start it", async () => {
  const page = show({ beside: { id: "c_2", title: "Loyalty card", group: "UI" } });
  expect(page.text()).toContain("Session prepared in UILoyalty card");
  await press(/^Start/);
  expect(page.begin).toHaveBeenCalledWith("c_2");
  await press(/^Read$/);
  expect(window.location.hash).toBe("#c_2");
});

test("answers stay while the user looks at another part", async () => {
  show({ phase: "questions", tabs: [tab("now", "Questions"), LOG], front: "now", questions: [{ tag: "", q: "Which name?", why: "", options: [], picture: "" }] });
  fireEvent.change(screen.getByRole("textbox", { name: "Which name?" }), { target: { value: "Fennec" } });
  await press(/^Log/);
  expect(screen.queryByRole("textbox", { name: "Which name?" })).toBeNull();
  await press(/^Questions/);
  expect(screen.getByRole<HTMLInputElement>("textbox", { name: "Which name?" }).value).toBe("Fennec");
});

test("what was prepared for some files is not kept for the next ones", async () => {
  const files = tab("files", "Files", 1);
  const page = show({ approval, tabs: [files, LOG], front: "log" });
  await press(/^Files/);
  fireEvent.change(screen.getByRole("textbox", { name: "Commit message" }), { target: { value: "feat: old words" } });
  fireEvent.click(screen.getByRole("checkbox", { name: "a.py" }));
  page.change({ approval: null, tabs: [LOG] });
  page.change({ approval: { ...approval, message: "fix: new work" } });
  expect(screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Commit message" }).value).toBe("fix: new work");
  expect(page.text()).toContain("1 selected of 1");
});
