import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/client";
import type { Listener } from "../api/events";
import type { Item } from "../api/types";
import { listen } from "../api/events";
import { brain, build, makeBranch, makeEntry, makeFactory, makeFolders, makeItem, makePage, makeTree } from "../testing-items";
import { App } from "./App";

vi.mock("../api/client");
vi.mock("../api/events");
vi.mock("../terminal/screen", () => ({ showTerminal }));

const shop = makeTree([makeBranch("shop", [makeEntry("c_1"), makeEntry("c_2")])]);

/** Stands for the terminal itself: what it links to, and what it was told. */
const { showTerminal, focus, leave } = vi.hoisted(() => {
  const [focus, leave] = [vi.fn<() => void>(), vi.fn<() => void>()];
  return { focus, leave, showTerminal: vi.fn<(box: HTMLElement, address: string, onEnd: () => void) => object>(() => ({ focus, leave })) };
});

const plan = { ...build, id: "plan", name: "Plan", on: false };
/** Brings her model. */
const vera = { ...plan, id: "a1", name: "Vera", model: "Qwen4" };

let server: Listener;
beforeEach(() => {
  vi.mocked(listen).mockImplementation((listener) => {
    server = listener;
    return () => undefined;
  });
  vi.mocked(api.wake).mockResolvedValue(undefined);
  vi.mocked(api.getStatus).mockResolvedValue({ model: "m", served: ["m"], context: 100, tight: 80, reachable: true });
  vi.mocked(api.getBrain).mockResolvedValue(brain);
  vi.mocked(api.getHosts).mockResolvedValue({ ready: [build, plan], team: [vera] });
  vi.mocked(api.getTree).mockResolvedValue(shop);
  vi.mocked(api.getItem).mockImplementation(async (id) => makeItem({ id, title: `Title of ${id}` }));
  vi.mocked(api.getFiling).mockImplementation(async ({ folder, filing = "ask" }) =>
    folder === "" ? [] : ["ask", "session"].map((value) => ({ value, label: value, on: value === filing, off_limits: false })),
  );
});
const start = () => act(async () => void render(<App />));
const heading = () => screen.queryByRole("heading", { level: 2 })?.textContent;

test("it opens on a new request, which says what waits for the user", async () => {
  vi.mocked(api.getTree).mockResolvedValue({ ...shop, you: 1, waiting: [makeEntry("c_1")] });
  await start();
  expect(heading()).toBe("New request");
  await act(async () => fireEvent.click(within(screen.getByRole("list", { name: "Waiting for you" })).getByRole("button")));
  expect(heading()).toBe("Title of c_1");
});

test("the first words of a new request make its conversation", async () => {
  vi.mocked(api.createItem).mockResolvedValue(makeItem({ id: "c_9" }));
  vi.mocked(api.act).mockResolvedValue(makeItem({ id: "c_9", title: "Hello" }));
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_9", title: "Hello" }));
  await start();
  const line = screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
  fireEvent.change(line, { target: { value: "Hello" } });
  await act(async () => fireEvent.keyDown(line, { key: "Enter" }));
  expect(api.createItem).toHaveBeenCalledWith({ folder: "", group: "", filing: undefined }, "Hello");
  expect(api.act).toHaveBeenCalledWith("c_9", "messages", { text: "Hello", files: [], typed: true });
  expect([heading(), line.value, window.location.hash]).toEqual(["Hello", "", "#c_9"]);
});

test("a new request starts with who was picked, and the next one with the agent of the session", async () => {
  vi.mocked(api.createItem).mockResolvedValue(makeItem({ id: "c_9" }));
  vi.mocked(api.act).mockResolvedValue(makeItem({ id: "c_9", host: plan }));
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_9", host: plan }));
  await start();
  const pick = async (from: RegExp, name: RegExp) => {
    await act(async () => void fireEvent.click(screen.getByRole("button", { name: from })));
    await act(async () => void fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name })));
  };
  expect(screen.getByRole("button", { name: "Answers with Qwen4" })).toBeTruthy();
  await pick(/talk to Build/, /Vera/);
  expect(screen.queryByRole("button", { name: /^Answers with/ }), "she brings hers").toBeNull();
  await pick(/talk to Vera/, /Plan/);
  const line = screen.getByRole("textbox", { name: "Message" });
  fireEvent.change(line, { target: { value: "A card" } });
  await act(async () => fireEvent.keyDown(line, { key: "Enter" }));
  expect(api.createItem).toHaveBeenCalledWith({ folder: "", group: "", agent: "plan" }, "A card");
  await pick(/talk to Plan/, /Build/);
  expect(api.act).toHaveBeenLastCalledWith("c_9", "settings", { agent: "" });
});

test("a new request can be left to a team at once", async () => {
  vi.mocked(api.createItem).mockResolvedValue(makeItem({ id: "c_9" }));
  vi.mocked(api.act).mockResolvedValue(makeItem({ id: "c_9" }));
  vi.mocked(api.getLaunch).mockResolvedValue({ flows: [{ id: "w1", name: "Feature", about: "5 steps" }], ready: [] });
  await start();
  fireEvent.change(screen.getByRole("textbox", { name: "Message" }), { target: { value: "Add a card" } });
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: /^Hand over/ })));
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: /Feature/ })));
  expect(api.act).toHaveBeenCalledWith("c_9", "handoff", { text: "Add a card", files: [], flow: "w1" });
  expect(window.location.hash).toBe("#c_9");
});

test("words sent to a session that is still being read are for it", async () => {
  window.location.hash = "c_1";
  vi.mocked(api.getItem).mockReturnValue(new Promise(() => undefined));
  vi.mocked(api.act).mockRejectedValueOnce(new Error("no link"));
  await start();
  const line = screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
  fireEvent.change(line, { target: { value: "Hello" } });
  await act(async () => fireEvent.keyDown(line, { key: "Enter" }));
  expect(line.value).toBe("Hello");
  vi.mocked(api.act).mockResolvedValue(makeItem({ id: "c_1", title: "Hello" }));
  await act(async () => fireEvent.keyDown(line, { key: "Enter" }));
  expect(api.act).toHaveBeenLastCalledWith("c_1", "messages", { text: "Hello", files: [], typed: true });
  expect(heading()).toBe("Hello");
  expect(api.createItem).not.toHaveBeenCalled();
});

test("a command that wants a password opens the terminal where it waits", async () => {
  window.location.hash = "c_1";
  vi.mocked(api.getCommands).mockResolvedValue({ picks: [], command: null, called: "" });
  const ran = { output: "", place: "On your machine, in ~/shop", end: "in the terminal: the agent does not see it", failed: false, terminal: true };
  const said = { role: "system", by: null, text: "sudo ls", files: [], command: "", prompt: [], work: null, time: "", speed: "", at: 1, failed: false, detail: "", summed: false, note: "", offers: [], keeps: [], ran } as const;
  await start();
  const line = screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
  const send = async (value: string, messages: Item["messages"]) => {
    vi.mocked(api.act).mockResolvedValue(makeItem({ id: "c_1", messages }));
    fireEvent.change(line, { target: { value } });
    await act(async () => fireEvent.keyDown(line, { key: "Enter" }));
  };
  const terminal = () => screen.queryByRole("complementary", { name: "Terminal" });
  await send("!ls", [{ ...said, text: "ls", ran: { ...ran, terminal: false }, files: [], prompt: [], offers: [], keeps: [] }]);
  expect(terminal()).toBeNull();
  await send("!sudo ls", [{ ...said, files: [], prompt: [], offers: [], keeps: [] }]);
  expect(await screen.findByRole("complementary", { name: "Terminal" })).toBeTruthy();
});

test("words that start another session open it, and leave nothing in the line", async () => {
  window.location.hash = "c_1";
  vi.mocked(api.act).mockResolvedValue(makeItem({ id: "c_9", title: "Look" }));
  vi.mocked(api.getCommands).mockResolvedValue({ picks: [], command: null, called: "" });
  await start();
  const line = () => screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
  fireEvent.change(line(), { target: { value: "#session look" } });
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_9", title: "Look" }));
  await act(async () => fireEvent.keyDown(line(), { key: "Enter" }));
  expect([window.location.hash, heading(), line().value]).toEqual(["#c_9", "Look", ""]);
  expect(localStorage.getItem("draft c_1")).toBeNull();
});

test("a change of the server is read again, an answer that comes too late is not shown", async () => {
  window.location.hash = "c_1";
  await start();
  expect(heading()).toBe("Title of c_1");
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_1", title: "Newer", updated: 5 }));
  await act(async () => server.onChange({ id: "c_1" }));
  expect(heading()).toBe("Newer");
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_1", title: "Older", updated: 4 }));
  await act(async () => server.onChange({ id: "c_1" }));
  expect(heading()).toBe("Newer");
});

test("what the agent does now is shown as it comes, without reading anything again", async () => {
  window.location.hash = "c_1";
  await start();
  const read = vi.mocked(api.getItem).mock.calls.length;
  const live = { rows: [{ row: "words", text: "I look at it" } as const], line: "Writing", asks: null };
  await act(async () => server.onChange({ id: "c_1", live }));
  expect(screen.getByText("I look at it")).toBeTruthy();
  await act(async () => server.onChange({ id: "c_2", live: { rows: [], line: "Other", asks: null } }));
  expect(screen.getByText("I look at it")).toBeTruthy();
  expect(vi.mocked(api.getItem).mock.calls).toHaveLength(read);
});

test("a refusal is said in the words of the server", async () => {
  window.location.hash = "c_1";
  await start();
  vi.mocked(api.act).mockRejectedValue(new Error("conversation is busy", { cause: "os error 30" }));
  const line = screen.getByRole("textbox", { name: "Message" });
  fireEvent.change(line, { target: { value: "Hello" } });
  await act(async () => fireEvent.keyDown(line, { key: "Enter" }));
  expect(screen.getByRole("alert").textContent).toBe("conversation is busy");
  expect(screen.getByText("os error 30")).toBeTruthy();
});

test("an open session has a way back to the tree, and says how many wait", async () => {
  vi.mocked(api.getTree).mockResolvedValue({ ...shop, you: 2, serving: "c_2" });
  window.location.hash = "c_1";
  await start();
  expect(screen.getByRole("button", { name: "Sessions, 2 for you" })).toBeTruthy();
  expect(screen.getAllByRole("img", { name: "Its app runs" })).toHaveLength(1);
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Sessions 2" }));
    await vi.waitFor(() => expect(heading()).toBe("New request"));
  });
});

test("the edge of the tree moves with the arrows and is remembered", async () => {
  await start();
  const edge = screen.getByRole("separator");
  fireEvent.keyDown(edge, { key: "ArrowRight" });
  expect([edge.getAttribute("aria-valuenow"), localStorage.getItem("treeWidth")]).toEqual(["304", "304"]);
  fireEvent.doubleClick(edge);
  expect(edge.getAttribute("aria-valuenow")).toBe("288");
});

test("the bar of the sessions folds with its button or a key, and stays so", async () => {
  vi.mocked(api.getTree).mockResolvedValue({ ...shop, you: 2 });
  window.location.hash = "c_1";
  await start();
  const dock = screen.getByRole("button", { name: "Sessions, 2 for you" });
  const seen = () => [dock.getAttribute("aria-expanded"), dock.textContent, localStorage.getItem("sideFolded")];
  fireEvent.click(screen.getByRole("button", { name: "Hide the sessions (B)" }));
  // What waits for the user is out of sight: it is said there.
  expect(seen()).toEqual(["false", "2", "yes"]);
  fireEvent.keyDown(document.body, { key: "b" });
  expect(seen()).toEqual(["true", "", null]);
});

test("all the projects fold at once and unfold at once, unless something is looked for", async () => {
  const projects = [makeBranch("shop", [makeEntry("c_1")], "UI", [makeEntry("c_2")]), makeBranch("zoo", [makeEntry("c_3")])];
  vi.mocked(api.getTree).mockResolvedValue(makeTree(projects));
  await start();
  const leaves = () => document.querySelectorAll(".leaf").length;
  const press = (name: string) => act(async () => void fireEvent.click(screen.getByRole("button", { name })));
  await press("UI");
  await press("Collapse all");
  expect([leaves(), localStorage.getItem("foldedBranches")?.includes("zoo")]).toEqual([0, true]);
  await press("Expand all");
  expect([leaves(), localStorage.getItem("foldedBranches")]).toEqual([3, "[]"]);
  vi.mocked(api.getTree).mockResolvedValue(makeTree(projects, { narrowed: true }));
  await act(async () => server.onOpen());
  expect(screen.queryByRole("button", { name: "Collapse all" })).toBeNull();
});

test("removing the project of the open session closes it", async () => {
  window.location.hash = "c_1";
  await start();
  const project = (await api.getItem("c_1")).project;
  vi.mocked(api.getTree).mockResolvedValue(makeTree([{ ...makeBranch(project.label, [makeEntry("c_1")]), key: project.key }]));
  await act(async () => server.onOpen());
  fireEvent.click(screen.getByRole("button", { name: `Remove ${project.label} from Fennec` }));
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Remove" })));
  expect(api.arrange).toHaveBeenLastCalledWith("projects/remove", { key: project.key });
  await vi.waitFor(() => expect(heading()).toBe("New request"));
});

test("a lost server is said until it is back", async () => {
  await start();
  act(() => server.onLost());
  expect(screen.getByText("Fennec is not running")).toBeTruthy();
  await act(async () => server.onOpen());
  expect(screen.queryByText("Fennec is not running")).toBeNull();
});

test("the keys follow the tree as it is shown", async () => {
  vi.mocked(api.getTree).mockResolvedValue(
    makeTree([makeBranch("shop", [makeEntry("c_1")], "UI", [makeEntry("c_2")]), makeBranch("zoo", [makeEntry("c_3")])]),
  );
  window.location.hash = "c_1";
  await start();
  const press = (key: string) => act(async () => void fireEvent.keyDown(document.body, { key }));
  await press("j");
  expect(window.location.hash).toBe("#c_2");
  await press("k");
  fireEvent.click(screen.getByRole("button", { name: "UI" }));
  await press("j");
  expect(window.location.hash).toBe("#c_3");
});

test("what is looked for is asked to the server", async () => {
  await start();
  await act(async () => void fireEvent.change(screen.getByRole("textbox", { name: "Find a session" }), { target: { value: "ui" } }));
  expect(api.getTree).toHaveBeenLastCalledWith({ find: "ui", only: null });
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Your turn" })));
  expect(api.getTree).toHaveBeenLastCalledWith({ find: "ui", only: "you" });
});

test("a new request starts in the project and the group it is asked in", async () => {
  vi.mocked(api.getTree).mockResolvedValue(makeTree([makeBranch("shop", [makeEntry("c_1")], "UI")]));
  vi.mocked(api.createItem).mockResolvedValue(makeItem({ id: "c_9" }));
  vi.mocked(api.act).mockResolvedValue(makeItem({ id: "c_9" }));
  window.location.hash = "c_1";
  await start();
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "New session in UI" })));
  const line = screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
  await act(() => vi.waitFor(() => expect(heading()).toBe("New request")));
  expect(document.activeElement).toBe(line);
  // Its files can already be told to go by themselves.
  const files = screen.getByRole<HTMLSelectElement>("combobox", { name: /^Who puts the files/ });
  await act(async () => void fireEvent.change(files, { target: { value: "session" } }));
  expect(files.value).toBe("session");
  fireEvent.change(line, { target: { value: "Hello" } });
  await act(async () => fireEvent.keyDown(line, { key: "Enter" }));
  expect(api.createItem).toHaveBeenCalledWith({ folder: "/home/me/shop", group: "UI", filing: "session" }, "Hello");
});

const sayInShop = async () => {
  const line = screen.getByRole("textbox", { name: "Message" });
  fireEvent.change(line, { target: { value: "For the shop" } });
  await act(async () => fireEvent.keyDown(line, { key: "Enter" }));
};
const pressPlus = () => act(async () => void fireEvent.click(screen.getByRole("button", { name: "New session in shop" })));

test.each(["words", "a file"])("a session that %s started elsewhere does not take the place of the one asked for since", async (what) => {
  let arrive: (made: Item) => void = () => undefined;
  vi.mocked(api.createItem).mockReset().mockReturnValueOnce(new Promise((done) => (arrive = done)));
  vi.mocked(api.act).mockImplementation(async (id) => makeItem({ id }));
  vi.mocked(api.hand).mockResolvedValue({ path: ".fennec/a.csv", name: "a.csv", kind: "file" });
  await start();
  const line = screen.getByRole("textbox", { name: "Message" });
  if (what === "words") {
    fireEvent.change(line, { target: { value: "Elsewhere" } });
    await act(async () => fireEvent.keyDown(line, { key: "Enter" }));
  } else {
    await act(async () => fireEvent.change(screen.getByLabelText("Files to add"), { target: { files: [new File(["a"], "a.csv")] } }));
  }
  // Its folder is being copied: it can take seconds.
  await pressPlus();
  await act(async () => arrive(makeItem({ id: "c_8" })));
  expect([heading(), window.location.hash]).toEqual(["New request", ""]);
  // What was asked for it still went to it.
  if (what === "words") expect(api.act).toHaveBeenCalledWith("c_8", "messages", { text: "Elsewhere", files: [], typed: true });
  else expect(api.hand).toHaveBeenCalledWith("c_8", expect.any(File));
  vi.mocked(api.createItem).mockResolvedValue(makeItem({ id: "c_9" }));
  await sayInShop();
  expect(api.createItem).toHaveBeenLastCalledWith({ folder: "/home/me/shop", group: "" }, "For the shop");
  expect(window.location.hash).toBe("#c_9");
  localStorage.clear();
});

test("a new request goes while the session asked for before is still being made, and a second Enter sends nothing twice", async () => {
  let arrive: (made: Item) => void = () => undefined;
  vi.mocked(api.createItem).mockReset().mockReturnValueOnce(new Promise((done) => (arrive = done)));
  vi.mocked(api.act).mockImplementation(async (id) => makeItem({ id }));
  await start();
  const line = screen.getByRole("textbox", { name: "Message" });
  fireEvent.change(line, { target: { value: "Elsewhere" } });
  for (const _ of [1, 2]) await act(async () => fireEvent.keyDown(line, { key: "Enter" }));
  expect(api.createItem).toHaveBeenCalledTimes(1);
  await pressPlus();
  vi.mocked(api.createItem).mockResolvedValue(makeItem({ id: "c_9" }));
  await sayInShop();
  expect(api.createItem).toHaveBeenLastCalledWith({ folder: "/home/me/shop", group: "" }, "For the shop");
  expect(window.location.hash).toBe("#c_9");
  await act(async () => arrive(makeItem({ id: "c_8" })));
  expect(api.act).toHaveBeenCalledWith("c_8", "messages", { text: "Elsewhere", files: [], typed: true });
  expect(window.location.hash).toBe("#c_9");
  localStorage.clear();
});

test("the figures take the place of the sessions, and what waits is still said", async () => {
  vi.mocked(api.getTree).mockResolvedValue({ ...shop, you: 2 });
  vi.mocked(api.getProfile).mockResolvedValue({ samples: [], timings: [] });
  await start();
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Machine" })));
  expect(heading()).toBe("Machine");
  expect(screen.getByRole("button", { name: /^Sessions/ }).textContent).toBe("2");
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: /^Sessions/ })));
  expect(screen.getByRole("textbox", { name: "Message" })).toBeTruthy();
});

/** What the browser does when the user goes back, or follows a link. */
const goTo = (address: string) =>
  act(async () => {
    window.location.hash = address;
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  });

test("each screen has its address: a reload and the way back find it", async () => {
  vi.mocked(api.getProfile).mockResolvedValue({ samples: [], timings: [] });
  window.location.hash = "usage";
  await start();
  expect(heading()).toBe("Machine");
  await goTo("c_1");
  expect(heading(), "what a notification does").toBe("Title of c_1");
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Settings" })));
  expect(window.location.hash).toBe("#settings");
  await act(async () => void fireEvent.click(within(screen.getByRole("navigation", { name: "Fennec" })).getByRole("button", { name: /^Sessions/ })));
  expect(window.location.hash).toBe("#c_1");
  await goTo("settings/nothing");
  expect(screen.getByRole("button", { name: "Looks" }).getAttribute("aria-current")).toBe("page");
});

test("an answer is seen once its session is before the eyes of the user", async () => {
  const focused = vi.spyOn(document, "hasFocus").mockReturnValue(false);
  vi.mocked(api.getProfile).mockResolvedValue({ samples: [], timings: [] });
  vi.mocked(api.getItem).mockImplementation(async (id) => makeItem({ id, unseen: true }));
  vi.mocked(api.act).mockResolvedValue(makeItem());
  window.location.hash = "c_1";
  await start();
  expect(api.act, "the user is in another window").not.toHaveBeenCalled();
  await goTo("usage");
  focused.mockReturnValue(true);
  await act(async () => void fireEvent.focus(window));
  expect(api.act, "it is behind another screen").not.toHaveBeenCalled();
  await goTo("c_1");
  expect(api.act).toHaveBeenCalledWith("c_1", "seen");
});

test("a picked folder is ready to be written for, and no session is made before the first words", async () => {
  vi.mocked(api.listFolders).mockResolvedValue(makeFolders());
  vi.mocked(api.createItem).mockResolvedValue(makeItem({ id: "c_9" }));
  await start();
  await act(async () => fireEvent.click(screen.getByRole("button", { name: /^Another folder/ })));
  fireEvent.change(screen.getByLabelText("Folder to work in"), { target: { value: "~/shop" } });
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Use this folder" })));
  expect(api.getFiling).toHaveBeenCalledWith({ folder: "~/shop", group: "" });
  expect(screen.getByRole("button", { name: /^shop/, pressed: true })).toBeTruthy();
  expect(api.createItem).not.toHaveBeenCalled();
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.activeElement?.className).toBe("composer__input");
});

test("a new project is made and started in it, not in No folder", async () => {
  vi.mocked(api.listFolders).mockResolvedValue(makeFolders());
  vi.mocked(api.makeFolder).mockResolvedValue(makeFolders({ path: "~/shop" }));
  await start();
  await act(async () => fireEvent.click(screen.getByRole("button", { name: /^New project/ })));
  fireEvent.change(screen.getByLabelText("Project name"), { target: { value: "shop" } });
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Create and start" })));
  expect(api.makeFolder).toHaveBeenCalledWith("", "shop");
  expect(api.getFiling).toHaveBeenCalledWith({ folder: "~/shop", group: "" });
  expect(screen.getByRole("button", { name: /^shop/, pressed: true })).toBeTruthy();
  expect(api.createItem).not.toHaveBeenCalled();
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a new request starts again from a folder, and shows what waits for the user", async () => {
  const recent = { ...makeBranch("shop", []), path: "~/shop", at: 1 };
  const waiting = makeEntry("c_2", { title: "Choose a colour" });
  const last = makeEntry("c_3", { title: "Add a card" });
  vi.mocked(api.getTree).mockResolvedValue({ ...shop, recent: [recent], waiting: [waiting], lately: [last] });
  await start();
  expect(within(screen.getByRole("list", { name: "Go on with" })).getByRole("button", { name: /Add a card/ })).toBeTruthy();
  const folder = () => screen.getByRole("button", { name: /~\/shop/ });
  expect(folder().ariaPressed).toBe("false");
  await act(async () => void fireEvent.click(folder()));
  expect(folder().ariaPressed).toBe("true");
  expect(document.activeElement?.className).toBe("composer__input");
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: /Choose a colour/ })));
  expect(window.location.hash).toBe("#c_2");
});

test("the keys are behind one key", async () => {
  await start();
  await act(async () => void fireEvent.keyDown(document.body, { key: "?" }));
  expect(screen.getByRole("dialog", { name: /^Keys/ })).toBeTruthy();
});

test("nothing is said to a prepared session, and a new request is ready to be typed from it", async () => {
  const prepared = { request: "Add a card", knows: [], from: "c_1", from_title: "The shop" };
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_2", prepared, tabs: [{ part: "now", label: "Request", count: null, calls: false }], front: "now" }));
  window.location.hash = "c_2";
  await start();
  expect(screen.queryByRole("textbox", { name: "Message" })).toBeNull();
  const request = screen.getByRole("textbox", { name: "Request" });
  await act(async () => void fireEvent.keyDown(document.body, { key: "/" }));
  expect(document.activeElement).toBe(request);
  act(() => request.blur());
  await act(async () => void fireEvent.keyDown(document.body, { key: "n" }));
  expect(document.activeElement).toBe(screen.getByRole("textbox", { name: "Message" }));
});

test("what is being typed is still there after a look at the figures, and no key acts on what is hidden", async () => {
  vi.mocked(api.getProfile).mockResolvedValue({ samples: [], timings: [] });
  const frame = { goal: "A site", brief: "", proof: "It opens", check: "", limits: [], tasks: [] };
  vi.mocked(api.getItem).mockResolvedValue(
    makeItem({ sheet: { kind: "plan", frame, proves_nothing: false }, tabs: [{ part: "now", label: "Plan", count: null, calls: false }], front: "now" }),
  );
  window.location.hash = "c_0a";
  await start();
  const line = () => screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
  fireEvent.change(line(), { target: { value: "a long message" } });
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Machine" })));
  expect(screen.queryByRole("textbox", { name: "Message" })).toBeNull();
  vi.mocked(api.act).mockClear();
  await act(async () => void fireEvent.keyDown(document.body, { key: "g" }));
  expect(api.act).not.toHaveBeenCalled();
  await act(async () => fireEvent.click(screen.getByRole("button", { name: /^Sessions/ })));
  expect(line().value).toBe("a long message");
});

test("the model is chosen before the first words, then for the open session", async () => {
  vi.mocked(api.think).mockResolvedValue({ ...brain, note: "Glimmer is not loaded: it loads first." });
  await start();
  const pick = async (name: string) => {
    fireEvent.click(screen.getByRole("button", { name: /^Answers with/ }));
    await act(async () => void fireEvent.click(screen.getByRole("button", { name })));
  };
  await pick("Glimmer");
  expect(api.think).toHaveBeenCalledWith({ model: "glimmer" });
  expect(screen.getByText(/loads first/)).toBeTruthy();
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_1", brain }));
  vi.mocked(api.act).mockResolvedValue(makeItem({ id: "c_1", brain }));
  await act(async () => {
    window.location.hash = "c_1";
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  });
  expect(screen.queryByText(/loads first/)).toBeNull();
  await pick("Glimmer");
  expect(api.act).toHaveBeenCalledWith("c_1", "settings", { model: "glimmer" });
});

test("pictures leave the conversation when the settings say so, and that is remembered", async () => {
  const messages = [{ role: "agent" as const, by: null, text: "![Two plates](plates.png)", files: [], command: "", prompt: [], work: null, time: "", speed: "", at: 1, failed: false, detail: "", summed: false, note: "", offers: [], keeps: [] }];
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_1", messages }));
  window.location.hash = "c_1";
  await start();
  expect(screen.getByRole("img", { name: "Two plates" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  fireEvent.click(screen.getByRole("checkbox", { name: /Show pictures/ }));
  fireEvent.click(within(screen.getByRole("navigation", { name: "Fennec" })).getByRole("button", { name: /^Sessions/ }));
  expect(screen.queryByRole("img", { name: "Two plates" })).toBeNull();
  expect(screen.getByRole("button", { name: "Two plates" })).toBeTruthy();
  expect(localStorage.getItem("linkedPictures")).toBe("yes");
});

const answered = "```bash\nbash /work/install.sh\n```\n```json\n{}\n```";

test("a block of commands runs in the terminal, which opens beside and stays until it ends or is hidden", async () => {
  window.location.hash = "c_1";
  const said = { role: "agent", by: null, text: answered, files: [], command: "", prompt: [], work: null, time: "", speed: "", at: 1, failed: false, detail: "", summed: false, note: "", offers: [], keeps: [] } as const;
  const item = makeItem({ id: "c_1", messages: [{ ...said, files: [], prompt: [], offers: [], keeps: [] }] });
  vi.mocked(api.getItem).mockResolvedValue(item);
  vi.mocked(api.act).mockResolvedValue(item);
  vi.mocked(api.terminalAddress).mockImplementation((id) => `ws://fennec/${id}`);
  await start();
  // Only commands have the button.
  const button = screen.getByRole("button", { name: "Run in the terminal" });
  await act(async () => fireEvent.click(button));
  expect(api.act).toHaveBeenCalledWith("c_1", "terminal", { text: "bash /work/install.sh\n" });
  await screen.findByRole("complementary", { name: "Terminal" });
  expect(showTerminal.mock.lastCall?.[1]).toBe("ws://fennec/c_1");
  focus.mockClear();
  await act(async () => fireEvent.click(button));
  expect(focus).toHaveBeenCalled();
  expect(showTerminal).toHaveBeenCalledOnce();
  act(() => showTerminal.mock.lastCall?.[2]());
  expect(screen.queryByRole("complementary", { name: "Terminal" })).toBeNull();
  expect(leave).toHaveBeenCalledOnce();
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Open a terminal" })));
  fireEvent.click(screen.getByRole("button", { name: "Hide the terminal" }));
  expect(screen.queryByRole("complementary", { name: "Terminal" })).toBeNull();
});

test("the preview stands beside the chat on demand, and its part takes it back", async () => {
  window.location.hash = "c_1";
  const tabs = [
    { part: "log", label: "Chat", count: null, calls: false },
    { part: "preview", label: "Preview", count: 2, calls: false },
  ] as const;
  const item = makeItem({ id: "c_1", tabs: [...tabs], pages: [makePage("a.html"), makePage("b.html")], guide: { path: "CLAUDE.md", note: "" } });
  vi.mocked(api.getText).mockResolvedValue([]);
  vi.mocked(api.getItem).mockImplementation(async (id) => (id === "c_1" ? item : makeItem({ id })));
  await start();
  const container = document.body;
  const aside = () => container.querySelector<HTMLElement>(".app__aside");
  const press = (name: RegExp | string) => act(async () => fireEvent.click(screen.getByRole("button", { name })));
  const tab = () => container.querySelector(".tabs [aria-current]")?.textContent;
  expect(aside()).toBeNull();
  await act(async () => fireEvent.keyDown(document.body, { key: "v" }));
  expect(aside()?.textContent).toContain("Pick what to look at");
  expect(tab()).toContain("Chat");
  await press(/^b.html/);
  expect(aside()?.querySelector("b")?.textContent).toBe("b.html");
  // So does a file that is spoken of, and the chat stays.
  await press("CLAUDE.md");
  expect([aside()?.querySelector("b")?.textContent, tab()]).toEqual(["CLAUDE.md", "Chat"]);
  await press(/^b.html/);
  // Another session has none; the first one finds its file again.
  await act(async () => void (window.location.hash = "c_2"));
  await waitFor(() => expect(aside()).toBeNull());
  await act(async () => void (window.location.hash = "c_1"));
  await waitFor(() => expect(aside()?.querySelector("b")?.textContent).toBe("b.html"));
  // Its part takes it back, on the same file, and gives it again.
  await press("Preview2");
  expect(aside()).toBeNull();
  expect(tab()).toContain("Preview");
  expect(container.querySelector(".preview__bar b")?.textContent).toBe("b.html");
  await press(/^Split view/);
  expect(tab()).toContain("Chat");
  expect(aside()?.querySelector("b")?.textContent).toBe("b.html");
  await press("Hide preview");
  expect(aside()).toBeNull();
});

test("the files stand beside the chat, once", async () => {
  window.location.hash = "c_1";
  const tabs = [
    { part: "log", label: "Chat", count: null, calls: false },
    { part: "files", label: "Files", count: 1, calls: false },
  ] as const;
  const filed = [{ id: "f", title: "1 file", place: "", tree: [], push: "", can_undo: true, undone: false }];
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_1", tabs: [...tabs], filed }));
  await start();
  const aside = () => document.querySelector<HTMLElement>(".app__aside");
  const press = (name: RegExp | string) => act(async () => fireEvent.click(screen.getByRole("button", { name })));
  await press("Files1");
  await press(/^Split view/);
  expect(document.querySelector(".tabs [aria-current]")?.textContent).toContain("Chat");
  expect(within(aside()!).getByRole("region", { name: "Files" })).toBeTruthy();
  // Its part takes it back.
  await press("Files1");
  expect(aside()).toBeNull();
  await press(/^Split view/);
  await press("Hide the files");
  expect(aside()).toBeNull();
});

test("what a server prints shows beside, stays once it ended, and is linked again when it starts again", async () => {
  window.location.hash = "c_1";
  const site = { id: 4, name: "site", command: "just dev", inside: "", port: null, press: "stop", note: "Running", tone: "running", address: "", round: 1 } as const;
  const changes = (): void => server.onChange({});
  const item = (more = {}) => makeItem({ id: "c_1", servers: { list: [{ ...site, ...more }], tone: "running" } });
  vi.mocked(api.getItem).mockResolvedValue(item());
  vi.mocked(api.getOffers).mockResolvedValue([]);
  vi.mocked(api.outputAddress).mockImplementation((id, one) => `ws://fennec/${id}/${one}`);
  await start();
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Servers" })));
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Output" })));
  const pane = await screen.findByRole("complementary", { name: "site" });
  expect(showTerminal.mock.lastCall?.[1]).toBe("ws://fennec/c_1/4");
  act(() => showTerminal.mock.lastCall?.[2]());
  const links = showTerminal.mock.calls.length;
  vi.mocked(api.getItem).mockResolvedValue(item({ press: "start", note: "Failed, exit code 1" }));
  await act(async () => changes());
  expect(pane.textContent).toContain("Failed, exit code 1");
  expect(showTerminal).toHaveBeenCalledTimes(links);
  vi.mocked(api.getItem).mockResolvedValue(item({ round: 2 }));
  await act(async () => changes());
  expect(showTerminal).toHaveBeenCalledTimes(links + 1);
  vi.mocked(api.getItem).mockResolvedValue(makeItem({ id: "c_1", servers: { list: [], tone: "calm" } }));
  await act(async () => changes());
  expect(screen.queryByRole("complementary", { name: "site" })).toBeNull();
});

test("Q writes a note for the project of the open session, and Alt+Q while writing", async () => {
  vi.mocked(api.getFactory).mockResolvedValue(makeFactory());
  window.location.hash = "c_1";
  await start();
  await act(async () => void fireEvent.keyDown(document.body, { key: "q" }));
  const project = screen.getByRole<HTMLSelectElement>("combobox", { name: "Project" });
  expect(project.value).toBe(makeItem().project.folder);
  await act(async () => void fireEvent(screen.getByRole("dialog"), new Event("cancel", { cancelable: true })));
  expect(screen.queryByRole("textbox", { name: "Note" })).toBeNull();
  await act(async () => void fireEvent.keyDown(screen.getByRole("textbox", { name: "Message" }), { key: "q", altKey: true }));
  expect(screen.getByRole("textbox", { name: "Note" })).toBeTruthy();
});
