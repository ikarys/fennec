import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { Approval, Board, DoneTask, Item, Message, Part, Progress, Report, Tab } from "../api/types";
import { keep, makeFace, makeItem, makeLine, makePage } from "../testing-items";
import { ItemPage } from "./ItemPage";
import type { ItemPageProps } from "./ItemPage";

const task = (id: string, status: DoneTask["status"], work: DoneTask["work"] = null): DoneTask => ({ id, title: `Task ${id}`, proof: `Proof ${id}`, summary: "", status, work, hands: [], back: 0, after: "", shows: null });
const progress: Progress = { marks: ["done", "now"], text: "Task 2 of 2", tasks: [task("a", "done"), task("b", "doing")], work: null, current: 1, under_way: true, lists: false };
const report: Report = {
  heading: "It is finished", options: [], picture: "", done: ["Made it"],
  proof: [{ trust: "verified", label: "Verified by Fennec", text: "Tests pass", command: "just test" }],
  evidence_label: "Evidence", evidence: "", went_wrong: false, removed: [], choices_label: "", choices: [], list_changes: [],
};
/** What the user approved. */
const agreed = { goal: "A **shop**", brief: "", proof: "It opens", check: "just test", limits: ["No push"], tasks: [] };
const said = (role: Message["role"], text: string): Message => ({ role, by: null, text, files: [], command: "", prompt: [], work: null, time: "", speed: "", at: 1, failed: false, detail: "", summed: false, note: "", offers: [], keeps: [] });
const tab = (part: Part, label: string, count: number | null = null): Tab => ({ part, label, count, calls: false });
const LOG = tab("log", "Chat");
/** The page of a conversation; with a sheet, that is what opens. */
const show = (changes: Partial<Item>, aim: ItemPageProps["aim"] = null) => {
  const doing = vi.fn<ItemPageProps["act"]>().mockResolvedValue(true);
  const begin = vi.fn<ItemPageProps["begin"]>().mockResolvedValue(undefined);
  const accept = vi.fn<ItemPageProps["accept"]>().mockResolvedValue(undefined);
  const terminal = { open: false, show: vi.fn<() => void>(), hide: vi.fn<() => void>(), watch: vi.fn<(server: number) => void>() };
  const side = { open: null, slot: document.createElement("aside"), path: "", review: vi.fn<() => void>(), show: vi.fn<(path: string) => void>(), hide: vi.fn<() => void>() };
  const page = (more: Partial<Item>) => {
    const parts: Partial<Item> = more.sheet ? { tabs: [tab("now", "Now"), LOG], front: "now" } : {};
    return <ItemPage item={makeItem({ ...parts, ...more })} aim={aim} pictures act={doing} fork={async () => undefined} accept={accept} begin={begin} keep={keep} terminal={terminal} side={side} />;
  };
  const shown = render(page(changes));
  return {
    act: doing,
    terminal,
    accept,
    begin,
    text: () => shown.container.textContent ?? "",
    change: (more: Partial<Item>) => shown.rerender(page({ ...changes, ...more })),
  };
};
const press = (name: RegExp) => act(async () => fireEvent.click(screen.getByRole("button", { name })));

test("a plan is approved or put off", async () => {
  const frame = { goal: "A **site**", brief: "", proof: "It opens", check: "just test", limits: ["No push"], tasks: [task("a", "todo")] };
  const page = show({ phase: "ready", sheet: { kind: "plan", frame, proves_nothing: true } });
  expect(page.text()).toContain("proves nothing");
  await press(/Go/);
  await press(/Drop the plan/);
  expect(page.act.mock.calls.map(([action]) => action)).toEqual(["start", "cancel"]);
});

test("a work shows its current task", () => {
  const page = show({ sheet: { kind: "work", frame: agreed, progress, now: { title: "Task b", gives: "", step: "Running the tests" }, started: 1 } });
  expect(page.text()).toContain("Running the tests");
  expect(document.querySelector('[aria-current="step"]')?.textContent).toContain("Task b");
});

test("what was done is under each task, and what is being done under the current one", async () => {
  const work = { summary: [{ text: "2 steps", tone: "plain" as const }], rows: [makeLine({ on: "make a" })] };
  const tasks = [task("a", "done", work), task("b", "doing")];
  const now = { title: "Task b", gives: "", step: "Running the tests" };
  const live = { rows: [makeLine({ on: "make b" })], line: "Running", asks: null };
  const page = show({ sheet: { kind: "work", frame: agreed, progress: { ...progress, tasks }, now, started: 1 }, live });
  expect(document.querySelector('[aria-current="step"]')?.textContent).toContain("make b");
  expect(page.text()).not.toContain("make a");
  await press(/2 steps/);
  expect(page.text()).toContain("make a");
  // In one piece: there is no list to put it under.
  page.change({ sheet: { kind: "work", frame: agreed, progress: { ...progress, tasks: [], work }, now, started: 1 } });
  expect(page.text()).toMatch(/2 steps.*make b/);
  page.change({ sheet: { kind: "report", frame: agreed, progress: { ...progress, tasks: [], work }, board: null, report, started: 1, ended: 2 }, live: null });
  expect(page.text()).toContain("2 steps");
});

test("a blocked work asks its question once, and the answer goes back to it", async () => {
  const asks = { ...report, heading: "Which colour?", options: [{ label: "Red", why: "Warm" }], proof: [] };
  const page = show({ sheet: { kind: "report", frame: agreed, progress, board: null, report: asks, started: 1, ended: 2 } });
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
  tree: [{ name: "a.py", path: "a.py", kind: "added", added: 1, removed: 0, seen: null, lost: false, files: 1, folded: false, children: [] }],
  count: 1, open: true, asks: true, brief: false, later: false, behind: "", lost: [], loss: "", unproved: false, analysis: "", message: "feat: a", auto_commit: false,
};
const result = { kind: "report", frame: agreed, progress, board: null, report, started: 1, ended: 2 } as const;
const decided: Partial<Item> = {
  phase: "done", sheet: result, approval,
  tabs: [tab("now", "Result"), tab("files", "Files", 1), tab("tasks", "Tasks", 2), LOG],
};

test("what was agreed stays under the work and its result", () => {
  const page = show(decided);
  expect(within(screen.getByText("What was agreed").closest("details") as HTMLElement).getByText("No push")).toBeTruthy();
  page.change({ sheet: { kind: "work", frame: agreed, progress, now: { title: "Task b", gives: "", step: "" }, started: 1 } });
  expect(screen.getByText("What was agreed")).toBeTruthy();
});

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

test("in a talk one line asks, until it is decided", async () => {
  const brief: Approval = { ...approval, brief: true, place: { folder: "~/shop", git: null } };
  const page = show({ approval: brief, tabs: [tab("files", "Files", 1), LOG], front: "log" });
  expect(page.text()).toContain("1 changed file for ~/shop");
  expect(screen.queryByText("Files for your folder")).toBeNull();
  await press(/Put in my folder/);
  expect(page.accept).toHaveBeenCalledWith({ paths: ["a.py"] });
  expect(screen.queryByRole("button", { name: /Bring up to date/ })).toBeNull();
  page.change({ approval: { ...brief, behind: "One of these files changed in your folder meanwhile." } });
  await press(/Bring up to date/);
  expect(page.act).toHaveBeenCalledWith("refresh");
  page.change({ approval: brief });
  await press(/^See$/);
  expect(screen.getByText("Files for your folder")).toBeTruthy();
  expect(screen.queryByRole("region", { name: "Files that wait" })).toBeNull();
  await press(/^Chat/);
  page.change({ approval: { ...brief, open: false, asks: false } });
  expect(screen.queryByRole("region", { name: "Files that wait" })).toBeNull();
});

test("a decision under the edge of the page is asked for in one line", () => {
  let look: (seen: boolean) => void = () => undefined;
  class Watch {
    constructor(tell: (seen: { isIntersecting: boolean }[]) => void) {
      look = (isIntersecting) => act(() => tell([{ isIntersecting }]));
    }
    observe(): void {}
    disconnect(): void {}
  }
  vi.stubGlobal("IntersectionObserver", Watch);
  show(decided);
  const line = () => screen.queryByRole("region", { name: "Files that wait" });
  look(false);
  expect(line()).toBeTruthy();
  look(true);
  expect(line()).toBeNull();
  vi.unstubAllGlobals();
});

test("the files that wait are asked for from every part, except where they are decided", async () => {
  const page = show({ ...decided, tabs: [...(decided.tabs ?? []), tab("preview", "Preview")] });
  const line = () => screen.queryByRole("region", { name: "Files that wait" });
  expect(line(), "the card of the result asks already").toBeNull();
  for (const part of [/^Preview/, /^Tasks/, /^Chat/]) {
    await press(part);
    expect(line()).toBeTruthy();
  }
  await press(/^Files/);
  expect(line()).toBeNull();
  page.change({ approval: { ...approval, unproved: true } });
  await press(/^Preview/);
  expect(screen.getByRole("button", { name: /Put in my folder anyway/ }).className).toContain("button--plain");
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
  expect(screen.queryByTitle("Read it in the chat")).toBeNull();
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
  expect(show({ sheet: { kind: "report", frame: agreed, progress, board: null, report: { ...report, removed: null }, started: 1, ended: 2 } }).text()).toContain(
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
  await press(/^Chat/);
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

/** Makes the view of the page as tall as wanted, as a browser would: jsdom measures nothing. */
const measure = (tall: number): HTMLElement => {
  const view = document.querySelector<HTMLElement>(".item__body")!;
  let top = Math.min(view.scrollTop, tall - 100);
  Object.defineProperties(view, {
    scrollHeight: { value: tall, configurable: true },
    clientHeight: { value: 100, configurable: true },
    scrollTop: { get: () => top, set: (to: number) => (top = Math.min(to, tall - 100)), configurable: true },
  });
  return view;
};
const scroll = (view: HTMLElement, to: number): void => {
  view.scrollTop = to;
  fireEvent.scroll(view);
};
const live = { rows: [{ row: "words", text: "I look at it" } as const], line: "Writing", asks: null };

test("the log follows what is being done until the user goes up, and again when asked", async () => {
  const page = show({ messages: [said("user", "Do it")], live });
  const view = measure(500);
  page.change({ updated: 2 });
  scroll(view, 400);
  expect(screen.queryByRole("button", { name: /Follow/ })).toBeNull();
  scroll(view, 300);
  measure(700);
  page.change({ updated: 3 });
  expect(view.scrollTop).toBe(300);
  await press(/Follow/);
  expect(view.scrollTop).toBe(600);
  expect(screen.queryByRole("button", { name: /Follow/ })).toBeNull();
});

test("what folds by itself does not stop following", () => {
  const page = show({ messages: [said("user", "Do it")], live });
  const view = measure(500);
  page.change({ updated: 2 });
  fireEvent.scroll(view);
  measure(300);
  page.change({ updated: 3 });
  // The browser tells it later, once something else has grown.
  measure(800);
  fireEvent.scroll(view);
  expect(screen.queryByRole("button", { name: /Follow/ })).toBeNull();
});

test("an answer is read from its start, unless the user reads something else", () => {
  const asked = [said("user", "Do it")];
  for (const [at, then] of [[400, 0], [200, 200]] as const) {
    const page = show({ messages: asked, live });
    const view = measure(500);
    page.change({ updated: 2 });
    scroll(view, at);
    page.change({ messages: [...asked, said("agent", "Done")], live: null });
    expect(view.scrollTop).toBe(then);
    cleanup();
  }
});

test("a message that was looked for is opened once, whatever is in front", async () => {
  const at = vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockImplementation(function (this: HTMLElement) {
    return this.classList.contains("said--found") ? 120 : 0;
  });
  const messages = [said("user", "Do it"), { ...said("agent", "Done"), at: 12.5 }, said("user", "Thanks")];
  const page = show({ messages, tabs: [tab("now", "Result"), LOG], front: "now" }, { at: 12.5 });
  expect(document.querySelector(".said--found")?.textContent).toContain("Done");
  expect(document.querySelector(".item__body")?.scrollTop).toBe(120);
  await press(/^Result/);
  page.change({ updated: 2 });
  expect(document.querySelector(".said--found")).toBeNull();
  at.mockRestore();
});

test("opening a step stops following: what comes next does not push it away", () => {
  const page = show({ messages: [said("user", "Do it")], live: { rows: [makeLine({ id: null, printed: "one" })], line: "Running", asks: null } });
  const view = measure(500);
  scroll(view, 400);
  fireEvent.click(screen.getByRole("button", { name: /Ran make/ }));
  measure(900);
  page.change({ updated: 2 });
  expect(view.scrollTop).toBe(400);
});

test("what is being done is one line under the other parts, and only its lines in the log", async () => {
  const activity = { plain: "Working on it", raw: "" };
  const page = show({ live, activity, tabs: [tab("preview", "Preview", 1), LOG], pages: [makePage("a.html")] });
  expect(page.text()).toContain("I look at it");
  expect(page.text()).not.toContain("Writing");
  await press(/^Preview/);
  expect(page.text()).toContain("Writing");
  expect(page.text()).not.toContain("I look at it");
});

test("the instructions of the project are one click away", async () => {
  const page = show({ guide: { path: "AGENTS.md", note: "The agent follows this file" } });
  await press(/AGENTS\.md/);
  expect(page.text()).toContain("Preview");
});

const errand = { number: 7, command: "nvidia-smi\nfree -h", why: "to see the memory", by_hand: false, repeats: true, programs: true, all: true, fences: false, server: "" };
const asking = (changes = {}): Partial<Item> => ({ live: { rows: [], line: "Waiting for your word", asks: { ...errand, ...changes } } });

test("a command of the agent waits, whole, until the user says what to do with it", async () => {
  const page = show(asking());
  expect(document.querySelector(".errand pre")?.textContent).toBe(errand.command);
  const scope = () => screen.getByRole("combobox", { name: "Don't ask again for" }) as HTMLSelectElement;
  await press(/^Run/);
  fireEvent.change(scope(), { target: { value: "session" } });
  await press(/^Run/);
  fireEvent.change(scope(), { target: { value: "programs" } });
  await press(/^Run/);
  fireEvent.change(scope(), { target: { value: "all" } });
  await press(/^Run/);
  await press(/Refuse/);
  expect(page.act.mock.calls).toEqual(
    ["run", "session", "programs", "all", "refuse"].map((word) => ["errand", { number: 7, word }]),
  );
  expect(page.terminal.show).not.toHaveBeenCalled();
  page.change({ live: null });
  expect(screen.queryByRole("region", { name: "Command to allow" })).toBeNull();
});

test("all that is without risk can be allowed at once, before a single command", async () => {
  const page = show(asking({ fences: true }));
  fireEvent.change(screen.getByRole("combobox", { name: "Don't ask again for" }), { target: { value: "fence" } });
  await press(/^Run/);
  expect(page.act).toHaveBeenLastCalledWith("errand", { number: 7, word: "fence" });
});

test("a command that wants a password only goes to the terminal, which opens once it went", async () => {
  const page = show(asking({ by_hand: true, repeats: false, programs: false, all: false }));
  expect(screen.queryByRole("button", { name: /^Run a/ })).toBeNull();
  expect(within(screen.getByRole("region", { name: "Command to allow" })).queryByRole("combobox")).toBeNull();
  page.act.mockResolvedValueOnce(false);
  await press(/Run in the terminal/);
  expect(page.terminal.show).not.toHaveBeenCalled();
  await press(/Run in the terminal/);
  expect(page.act).toHaveBeenLastCalledWith("errand", { number: 7, word: "terminal" });
  expect(page.terminal.show).toHaveBeenCalledOnce();
});

test("a server the agent asks for is started or refused, nothing else", async () => {
  const page = show(asking({ server: "site", repeats: false }));
  expect(page.text()).toContain("Start the server “site” from your folder?");
  expect(screen.queryByRole("button", { name: /Terminal/ })).toBeNull();
  await press(/^Start/);
  expect(page.act).toHaveBeenLastCalledWith("errand", { number: 7, word: "run" });
});

const filing = (on: string) => ["ask", "session", "always"].map((value) => ({ value, label: value, on: value === on, off_limits: false }));

test("a plan for a team says who does it, and settles where its files go", async () => {
  const frame = { goal: "A book", brief: "Maud has **red** boots", proof: "It reads well", check: "", limits: ["No text"], tasks: [task("t1", "todo")] };
  const [nora, otto] = [makeFace("a1", "Nora", "Writer"), makeFace("a2", "Otto", "Reader")];
  const crew = { flow: "Long text", parts: "1 chapter, each on its own", legs: [{ times: 0, hands: [{ face: nora, does: "Writes the bible" }] }, { times: 6, hands: [{ face: nora, does: "Writes it" }, { face: otto, does: "Reads it" }] }] };
  const page = show({ phase: "ready", sheet: { kind: "plan", frame, proves_nothing: false }, crew, filing: filing("ask") });
  expect(page.text()).toMatch(/what we will do, with Long text.*everyone must know.*red boots.*1 chapter, each on its own.*Nora6 ×NoraOttoYou decide.*Our limits/);
  const box = () => screen.queryByRole<HTMLInputElement>("checkbox", { name: /without asking/ });
  expect(box()?.checked).toBe(false);
  await act(async () => void fireEvent.click(box() as HTMLElement));
  expect(page.act).toHaveBeenLastCalledWith("settings", { filing: "session" });
  page.change({ filing: filing("session") });
  await act(async () => void fireEvent.click(box() as HTMLElement));
  expect(page.act).toHaveBeenLastCalledWith("settings", { filing: "ask" });
  // Already settled for the whole folder, or no folder at all.
  page.change({ filing: filing("always") });
  expect(box()).toBeNull();
  page.change({ filing: [] });
  expect(box()).toBeNull();
});

test("a part shows who has it, what was sent back, what it waits for and what it gave", () => {
  const hands = [{ face: makeFace("a1", "Nora"), mark: "done" as const }, { face: makeFace("a2", "Otto"), mark: "now" as const }];
  const tasks = [
    { ...task("a", "done"), shows: { path: "pictures/1 #a.png", picture: true } },
    { ...task("b", "doing"), hands, back: 2 },
    { ...task("c", "todo"), after: "The boat" },
  ];
  const page = show({ pages_at: 5, sheet: { kind: "work", frame: agreed, progress: { ...progress, tasks }, now: { title: "Six pictures", gives: "", step: "" }, started: 1 } });
  expect(screen.getByRole("img", { name: "Otto" }).className).toContain("face--now");
  expect(screen.getByTitle("Sent back 2×")).toBeTruthy();
  expect(page.text()).toContain("after The boat");
  // What a model named is an address like any other: it stays in the folder, and is read again when it changes.
  expect(screen.getByRole("button", { name: "Enlarge Task a" }).querySelector("img")?.getAttribute("src")).toBe("http://0a.localhost/pictures/1%20%23a.png?v=5");
});

const board: Board = {
  heading: "3 pictures, for you to decide", asks: "", pictures: true, reference: { path: "ref.png", picture: true }, unit: "picture",
  then: "Otto goes over the whole again", keep: "All good",
  pieces: ["p1", "p2", "p3"].map((id) => ({ id, title: `Picture ${id}`, note: "Otto: it fits", done: true, shows: { path: `${id}.png`, picture: true } })),
};
const judged = (changes: Partial<Board> = {}): Partial<Item> => ({ phase: "done", sheet: { ...result, board: { ...board, ...changes } } });

test("what a team made is kept in one go", async () => {
  const page = show(judged());
  expect(page.text()).toContain("Or tick what should be redone.");
  await press(/All good/);
  expect(page.act).toHaveBeenCalledWith("verdict", { good: true });
});

test("the pieces that are ticked are done again, with what to change in each", async () => {
  const page = show(judged());
  fireEvent.click(screen.getByRole("checkbox", { name: "Redo Picture p2" }));
  fireEvent.click(screen.getByRole("checkbox", { name: "Redo Picture p1" }));
  fireEvent.change(screen.getByRole("textbox", { name: "What should change in Picture p2?" }), { target: { value: " The hat is missing " } });
  expect(page.text()).toContain("The other one stays as it is, then Otto goes over the whole again");
  expect(screen.queryByRole("button", { name: /All good/ })).toBeNull();
  await press(/Redo 2 pictures/);
  expect(page.act).toHaveBeenLastCalledWith("verdict", { redo: [{ part: "p2", why: "The hat is missing" }, { part: "p1", why: "" }] });
  fireEvent.click(screen.getByRole("checkbox", { name: "Redo Picture p2" }));
  fireEvent.click(screen.getByRole("checkbox", { name: "Redo Picture p1" }));
  expect(screen.getByRole("button", { name: /All good/ })).toBeTruthy();
});

test("a picture opens beside the one they were all made from", async () => {
  show(judged());
  await press(/Enlarge Picture p1/);
  expect(within(screen.getByRole("dialog")).getAllByRole("img").map((one) => one.getAttribute("alt"))).toEqual(["Reference", "Picture p1"]);
});

test("a work in one piece is kept, or done again with what to change", async () => {
  const piece = { id: "", title: "The card", note: "Ada: it passes", done: true, shows: { path: "card.md", picture: false } };
  const page = show(judged({ unit: "", then: "", pictures: false, reference: null, pieces: [piece] }));
  expect(screen.queryByRole("checkbox")).toBeNull();
  expect(screen.getByRole<HTMLButtonElement>("button", { name: /Do it again/ }).disabled).toBe(true);
  fireEvent.change(screen.getByRole("textbox", { name: "What should change?" }), { target: { value: "In red" } });
  await press(/Do it again/);
  expect(page.act).toHaveBeenLastCalledWith("verdict", { redo: [{ part: "", why: "In red" }] });
  await press(/Read card.md|Read it/);
  expect(screen.getByRole("region", { name: "Preview" }).textContent).toContain("card.md");
});

test("a team that stops on its result asks there, once", () => {
  const asks = { ...report, heading: "Chapter 2 is late", options: [{ label: "Go on", why: "" }] };
  const page = show({ phase: "blocked", sheet: { ...result, report: asks, board: { ...board, asks: "Chapter 2 is late" } } });
  expect(page.text().split("Chapter 2 is late")).toHaveLength(2);
  expect(screen.queryByRole("radio")).toBeNull();
});

test("a session whose team works stays a session, and its files can go by themselves from the line that asks", async () => {
  const brief: Approval = { ...approval, brief: true, place: { folder: "~/shop", git: null } };
  const job = { face: makeFace("a1", "Sam"), flow: "Feature", canvas: null, trail: [] };
  const page = show({ job, approval: brief, can_always: true, tabs: [tab("files", "Files", 1), LOG], front: "log" });
  expect(page.text()).not.toContain("Sam, Feature");
  await press(/Always, in this session/);
  expect(page.act).toHaveBeenCalledWith("settings", { filing: "session" });
  page.change({ can_always: false });
  expect(screen.queryByRole("button", { name: /Always/ })).toBeNull();
});

test("the folder of the project opens from the head of its session, where there is one", async () => {
  const page = show({});
  await press(/Open the folder/);
  expect(page.act).toHaveBeenLastCalledWith("reveal", { path: "" });
  page.change({ project: { ...makeItem().project, folder: "" } });
  expect(screen.queryByRole("button", { name: /Open the folder/ })).toBeNull();
});
