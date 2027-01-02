import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import * as api from "../api/client";
import type { Brain, CommandChoice, CommandMenu, ComposerState, Handed, MindChange } from "../api/types";
import { Composer } from "./Composer";
import type { ComposerProps } from "./Composer";
import { quote } from "./quote";

vi.mock("../api/client");

const here = { id: "c_0a", folder: "" };
const state: ComposerState = {
  placeholder: "Say what you want", next: "", next_files: [], leave: "", can_hurry: false, waiting: [], can_stop: false, can_hand_over: true, wants_words: false, unfinished: "",
};
/** A file as the agent was handed it. */
const handed = (name: string): Handed => ({ path: `.fennec/${name}`, name, kind: name.endsWith(".png") ? "picture" : "file" });
const setup = (changes: Partial<ComposerState> = {}, sent = true, brain: Brain | null = null) => {
  const onMind = vi.fn<(change: MindChange) => Promise<unknown>>().mockResolvedValue(undefined);
  const onSend = vi.fn<(text: string, files: string[]) => Promise<boolean>>().mockResolvedValue(sent);
  const onMove = vi.fn<(step: 1 | -1) => void>();
  const onUnsay = vi.fn<(at: number) => Promise<boolean>>().mockResolvedValue(true);
  const onHurry = vi.fn<(at?: number) => Promise<unknown>>().mockResolvedValue(undefined);
  const onGoOn = vi.fn<() => Promise<unknown>>().mockResolvedValue(undefined);
  const onHandOver = vi.fn<(text: string, files: string[], flow: string) => Promise<boolean>>().mockResolvedValue(sent);
  const onNew = vi.fn<() => void>();
  const onCompact = vi.fn<() => Promise<unknown>>().mockResolvedValue(undefined);
  const onGive = vi.fn<ComposerProps["onGive"]>(async (file) => ({ place: "c_0a", file: handed(file.name), left: false }));
  render(
    <Composer
      place="c_0a"
      side=""
      here={here}
      state={{ ...state, ...changes }}
      brain={brain}
      host={null}
      onHost={() => undefined}
      onMind={onMind}
      closed={false}
      filing={[]}
      onFiling={async () => undefined}
      leave={[]}
      onLeave={async () => undefined}
      filesUrl="/f/"
      detail=""
      error=""
      onSend={onSend}
      onNew={onNew}
      onMove={onMove}
      onStop={async () => undefined}
      onUnsay={onUnsay}
      onHurry={onHurry}
      onHandOver={onHandOver}
      onGoOn={onGoOn}
      onGive={onGive}
      context={{ held: "159k of 200k", level: { used: 79, tight: 80, is_tight: false }, sums_up: false, cost: "11.0M in · 52k out" }}
      onCompact={onCompact}
    />,
  );
  return { onMind, onNew, onCompact, onGive, onSend, onUnsay, onHurry, onHandOver, onGoOn, onMove, field: screen.getByRole<HTMLTextAreaElement>("textbox") };
};

test("the context line above the composer says used of max, not a share", () => {
  setup();
  expect(screen.getByRole("button", { name: /159k of 200k/ })).toBeTruthy();
  expect(document.body.textContent).not.toContain("79%");
});

test("an empty line has nothing to send", () => {
  const { field } = setup();
  const send = screen.getByRole<HTMLButtonElement>("button", { name: "Send" });
  expect(send.disabled).toBe(true);
  fireEvent.change(field, { target: { value: "  " } });
  expect(send.disabled).toBe(true);
  fireEvent.change(field, { target: { value: "hello" } });
  expect(send.disabled).toBe(false);
});

test("Enter sends and empties the line, Shift+Enter does not", async () => {
  const { onSend, field } = setup();
  fireEvent.change(field, { target: { value: " hello " } });
  fireEvent.keyDown(field, { key: "Enter", shiftKey: true });
  expect(onSend).not.toHaveBeenCalled();
  await act(async () => fireEvent.keyDown(field, { key: "Enter" }));
  expect(onSend).toHaveBeenCalledWith("hello", []);
  expect(field.value).toBe("");
});

test("what was refused stays in the line", async () => {
  const { field } = setup({}, false);
  fireEvent.change(field, { target: { value: "hello" } });
  await act(async () => fireEvent.keyDown(field, { key: "Enter" }));
  expect(field.value).toBe("hello");
});

const press = (name: string | RegExp) => act(async () => void fireEvent.click(screen.getByRole("button", { name })));

test("what is written goes with the work handed over, to who is picked", async () => {
  const flows = [{ id: "w1", name: "Image series", about: "4 steps" }];
  vi.mocked(api.getLaunch).mockResolvedValue({ flows, ready: [] });
  const { onHandOver, field } = setup();
  fireEvent.change(field, { target: { value: "a loyalty card" } });
  await press(/^Hand over/);
  expect(onHandOver).not.toHaveBeenCalled();
  await press(/One agent/);
  expect(onHandOver).toHaveBeenLastCalledWith("a loyalty card", [], "");
  expect([field.value, screen.queryByRole("dialog")]).toEqual(["", null]);
  fireEvent.change(field, { target: { value: "six pictures" } });
  await press(/^Hand over/);
  await press(/Image series/);
  expect(onHandOver).toHaveBeenLastCalledWith("six pictures", [], "w1");
});

test("a workflow that is ready is added first, then picked: a refusal is said there", async () => {
  const way = { id: "text", name: "Long text", about: "hires 2 agents" };
  vi.mocked(api.getLaunch).mockResolvedValueOnce({ flows: [], ready: [way] });
  vi.mocked(api.manage).mockRejectedValueOnce(new Error("The team is full"));
  const { onHandOver } = setup();
  await press(/^Hand over/);
  await press(/Long text/);
  expect(screen.getByRole("alert").textContent).toBe("The team is full");
  vi.mocked(api.manage).mockResolvedValueOnce("w9");
  vi.mocked(api.getLaunch).mockResolvedValueOnce({ flows: [{ ...way, id: "w9", about: "4 steps" }], ready: [] });
  await press(/Long text/);
  expect(api.manage).toHaveBeenLastCalledWith("ready", { id: "text" });
  expect([screen.queryByRole("alert"), onHandOver.mock.calls]).toEqual([null, []]);
  await press(/Long text/);
  expect(onHandOver).toHaveBeenCalledWith("", [], "w9");
});

test("a session is not left before anything was said, and a team that stopped can go on", async () => {
  const { onGoOn, field } = setup({ wants_words: true, unfinished: "Feature" });
  const bigJob = () => screen.getByRole<HTMLButtonElement>("button", { name: /^Hand over/ });
  expect(bigJob().disabled).toBe(true);
  fireEvent.change(field, { target: { value: "a card" } });
  expect(bigJob().disabled).toBe(false);
  await press("Let Feature go on");
  expect(onGoOn).toHaveBeenCalled();
});

test("what waits can be changed in the line, or removed, unless it was read", async () => {
  const waiting = [
    { text: "in red", files: [handed("red.png")], at: 2, when: "read after this step", can_hurry: true },
    { text: "and big", files: [], at: 3, when: "sent as soon as it stops", can_hurry: false },
  ];
  const { onUnsay, onHurry, field } = setup({ waiting });
  expect(screen.getAllByText("read after this step")).toHaveLength(1);
  const press = (name: RegExp, at: number) => act(async () => fireEvent.click(screen.getAllByRole("button", { name })[at]!));
  // Only the one that is not on its way already can be sent now.
  expect(screen.getAllByRole("button", { name: /Send now/ })).toHaveLength(1);
  await press(/Send now/, 0);
  expect(onHurry.mock.calls).toEqual([[2]]);
  fireEvent.change(field, { target: { value: "please" } });
  await press(/change it/, 0);
  expect(field.value).toBe("in red\nplease");
  // What went with it comes back too.
  await press(/Remove red.png/, 0);
  await press(/Remove this message|Remove$/, 1);
  expect(onUnsay.mock.calls).toEqual([[2], [3]]);
  onUnsay.mockResolvedValue(false);
  await press(/change it/, 1);
  expect(field.value).toBe("in red\nplease");
});

test("the arrows move in the queue from an empty line only", () => {
  const { onMove, field } = setup();
  fireEvent.keyDown(field, { key: "ArrowDown" });
  fireEvent.change(field, { target: { value: "hello" } });
  fireEvent.keyDown(field, { key: "ArrowUp" });
  expect(onMove.mock.calls).toEqual([[1]]);
});

test("Tab takes the next step into the line, Enter alone sends nothing", async () => {
  const { onSend, field } = setup({ next: "add the tests" });
  expect(field.placeholder).toBe("add the tests");
  await act(async () => fireEvent.keyDown(field, { key: "Enter" }));
  expect(onSend).not.toHaveBeenCalled();
  expect(fireEvent.keyDown(field, { key: "Tab", shiftKey: true })).toBe(true);
  expect(field.value).toBe("");
  // Tab is taken from the page only while there is something to take.
  expect(fireEvent.keyDown(field, { key: "Tab" })).toBe(false);
  expect(field.value).toBe("add the tests");
  expect(fireEvent.keyDown(field, { key: "Tab" })).toBe(true);
  await act(async () => fireEvent.keyDown(field, { key: "Enter" }));
  expect(onSend).toHaveBeenCalledWith("add the tests", []);
});

test("the next step can be taken with the mouse", () => {
  const { field } = setup({ next: "add the tests" });
  fireEvent.click(screen.getByRole("button", { name: /Use/ }));
  expect(field.value).toBe("add the tests");
  expect(document.activeElement).toBe(field);
  expect(screen.queryByRole("button", { name: /Use/ })).toBeNull();
});

test("the line offers what can be done now", () => {
  setup({ can_stop: true, can_hand_over: false });
  expect(screen.getByRole("button", { name: /Stop/ })).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Hand over/ })).toBeNull();
});

test("the model and its effort are chosen beside the words, and what that stops is said", () => {
  const pick = (value: string, on: boolean) => ({ value, label: value.toUpperCase(), on, off_limits: false });
  const note = "Glimmer is not loaded: it loads first.";
  const { onMind } = setup({}, true, { told: "GLIMMER", agents: [], models: [pick("glimmer", true), pick("qwen", false)], efforts: [pick("low", false), pick("high", true)], note });
  const press = (name: string) => void fireEvent.click(screen.getByRole("button", { name }));
  expect(screen.getByText(note)).toBeTruthy();
  press("Answers with GLIMMER");
  press("LOW");
  press("QWEN");
  expect(onMind.mock.calls).toEqual([[{ effort: "low" }], [{ model: "qwen" }]]);
});

test("a model without efforts offers none", () => {
  setup({}, true, { told: "M", agents: [], models: [{ value: "m", label: "M", on: true, off_limits: false }], efforts: [], note: "" });
  fireEvent.click(screen.getByRole("button", { name: "Answers with M" }));
  expect(screen.queryByRole("group", { name: /Effort/ })).toBeNull();
});

test("what is typed stays in its session, through a reload too", async () => {
  let arrive = (_: boolean): void => undefined;
  const line = (place: string) => (
    <Composer
      place={place}
      side=""
      here={here}
      state={state}
      brain={null}
      host={null}
      onHost={() => undefined}
      closed={false}
      filing={[]}
      onFiling={async () => undefined}
      leave={[]}
      onLeave={async () => undefined}
      filesUrl="/f/"
      detail=""
      error=""
      onGive={async () => null}
      onMind={async () => undefined}
      onSend={() => new Promise((done) => (arrive = done))}
      onStop={async () => undefined}
      onUnsay={async () => true}
      onHurry={async () => undefined}
      onHandOver={async () => true}
      onGoOn={async () => undefined}
      onNew={() => undefined}
      context={null}
      onCompact={async () => undefined}
      onMove={() => undefined}
    />
  );
  const field = () => screen.getByRole<HTMLTextAreaElement>("textbox");
  const type = (value: string) => fireEvent.change(field(), { target: { value } });
  const { rerender, unmount } = render(line("new"));
  type("hello");
  rerender(line("c_0a"));
  expect(field().value).toBe("");
  type("other");
  unmount();
  const again = render(line("new"));
  expect(field().value).toBe("hello");
  // The session it makes is shown before the answer comes: only the line it left is emptied.
  await act(async () => fireEvent.keyDown(field(), { key: "Enter" }));
  again.rerender(line("c_0a"));
  await act(async () => arrive(true));
  expect(field().value).toBe("other");
  again.rerender(line("new"));
  expect(field().value).toBe("");
});

const choice = (name: string, act: CommandChoice["act"] = { do: "write", text: `/${name} ` }): CommandChoice => ({
  before: `/${name}`, word: "", after: "", what: `Does ${name}`, from: "yours", act,
});
const menu: CommandMenu = {
  picks: [choice("fix"), choice("model", { do: "model", model: "glimmer" }), choice("new", { do: "new" })],
  command: null,
  called: "",
};
const expected = { usage: "/fix <what>", what: "Fix a bug", path: "~/.claude/commands/fix.md", text: "Find the cause." };
/** Types a line for which the server knows this. */
const call = async (typed: string, known: CommandMenu, changes: Partial<ComposerState> = {}) => {
  vi.mocked(api.getCommands).mockResolvedValue(known);
  const shown = setup(changes);
  await act(async () => fireEvent.change(shown.field, { target: { value: typed } }));
  return shown;
};
const key = (field: HTMLElement, name: string) => act(async () => fireEvent.keyDown(field, { key: name }));
const chosen = () => screen.queryByRole("option", { selected: true })?.textContent;

test("a slash opens the commands of the session, words do not", async () => {
  vi.mocked(api.getCommands).mockClear();
  const { field } = await call("fix", menu);
  expect(api.getCommands).not.toHaveBeenCalled();
  await act(async () => fireEvent.change(field, { target: { value: "#ta" } }));
  expect(api.getCommands).toHaveBeenLastCalledWith("#ta", here);
  await act(async () => fireEvent.change(field, { target: { value: "/" } }));
  expect(api.getCommands).toHaveBeenLastCalledWith("/", here);
  expect(screen.getAllByRole("option")).toHaveLength(3);
  expect(field.getAttribute("aria-activedescendant")).toBe(screen.getByRole("option", { selected: true }).id);
});

test("the arrows choose a command, Enter takes it", async () => {
  const { field, onMind, onMove, onSend } = await call("/", menu);
  await key(field, "ArrowUp");
  expect(chosen()).toContain("/new");
  await key(field, "ArrowDown");
  expect(chosen()).toContain("/fix");
  await key(field, "Enter");
  expect(field.value).toBe("/fix ");
  await act(async () => fireEvent.change(field, { target: { value: "/m" } }));
  await key(field, "ArrowDown");
  await key(field, "Tab");
  expect(onMind).toHaveBeenCalledWith({ model: "glimmer" });
  expect([field.value, onMove.mock.calls.length, onSend.mock.calls.length]).toEqual(["", 0, 0]);
});

test("a file is named in the middle of the words", async () => {
  const file = { before: "", word: "READ", after: "ME.md", what: "", from: "changed", act: { do: "write" as const, text: "README.md " } };
  const { field, onSend } = await call("see @ now", { picks: [file], command: null, called: "" });
  expect(screen.queryByRole("listbox")).toBeNull();
  await act(async () => {
    field.setSelectionRange(5, 5);
    fireEvent.select(field);
  });
  expect(api.getCommands).toHaveBeenLastCalledWith("@", here);
  await key(field, "Enter");
  expect([field.value, field.selectionStart, onSend.mock.calls.length]).toEqual(["see README.md now", 14, 0]);
  expect(screen.queryByRole("listbox")).toBeNull();
});

test("a command is picked with the pointer too", async () => {
  const { field, onNew } = await call("/", menu);
  await act(async () => fireEvent.mouseDown(screen.getByRole("option", { name: /new/ })));
  expect([onNew.mock.calls.length, field.value]).toEqual([1, ""]);
});

test("Escape closes the list until something else is typed", async () => {
  const { field } = await call("/", menu);
  const leave = vi.fn<(event: KeyboardEvent) => void>();
  document.addEventListener("keydown", leave);
  await key(field, "Escape");
  document.removeEventListener("keydown", leave);
  expect([screen.queryByRole("listbox"), leave.mock.calls.length]).toEqual([null, 0]);
  await act(async () => fireEvent.change(field, { target: { value: "/f" } }));
  expect(screen.getByRole("listbox")).toBeTruthy();
});

test("a command written in full is sent by Enter, unless another one was chosen", async () => {
  const { field, onSend } = await call("/fix", { ...menu, command: expected, called: "" });
  await key(field, "ArrowDown");
  await key(field, "ArrowUp");
  await key(field, "Enter");
  expect(onSend).toHaveBeenCalledWith("/fix", []);
});

test("/compact sums up the conversation, and nothing is sent", async () => {
  const { field, onCompact, onSend } = await call("/compact", { picks: [choice("compact", { do: "compact" })], command: null, called: "" });
  await key(field, "Enter");
  expect([onCompact.mock.calls.length, onSend.mock.calls.length, field.value]).toEqual([1, 0, ""]);
});

test("words that were not looked at yet are sent as they are", async () => {
  const { field, onSend } = await call("/", menu);
  vi.mocked(api.getCommands).mockReturnValue(new Promise(() => undefined));
  await act(async () => fireEvent.change(field, { target: { value: "/fi" } }));
  await key(field, "Enter");
  expect(onSend).toHaveBeenCalledWith("/fi", []);
});

test("it says what the command being written expects, and what it says", async () => {
  await call("/fix the", { picks: [], command: expected, called: "" });
  expect(screen.getByText("/fix <what>")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "See what it says" }));
  expect(screen.getByRole("dialog").textContent).toContain("Find the cause.");
});

test("the word that calls something is set apart, wherever the caret is, and words are not", async () => {
  const apart = () => screen.getByRole("textbox").previousElementSibling;
  const { field } = await call("#session look at @src", { picks: [], command: null, called: "#session" });
  expect(api.getCommands).toHaveBeenCalledWith("#session", here);
  expect([apart()?.textContent, apart()?.querySelector("b")?.textContent]).toEqual(["#session look at @src", "#session"]);
  await act(async () => fireEvent.change(field, { target: { value: "look at #session" } }));
  expect(apart()).toBeNull();
});

test("a passage to answer is added under what is typed, as a quote", () => {
  const { field } = setup();
  fireEvent.change(field, { target: { value: "First" } });
  act(() => quote("Keep the sort by date?\nOr drop it?", "c_0a"));
  expect(field.value).toBe("First\n\n> Keep the sort by date?\n> Or drop it?\n");
  expect(document.activeElement).toBe(field);
  fireEvent.change(field, { target: { value: "" } });
  act(() => quote("said in the one beside", "c_0b"));
  expect(field.value).toBe("");
  act(() => quote(" alone ", "c_0a"));
  expect(field.value).toBe("> alone\n");
  fireEvent.change(field, { target: { value: "" } });
});

test("files picked, pasted or dropped show above the words, and go with them", async () => {
  const { field, onGive, onSend } = setup();
  fireEvent.change(field, { target: { value: "Look at" } });
  const shot = new File(["png"], "shot.png", { type: "image/png" });
  await act(async () => fireEvent.paste(field, { clipboardData: { files: [shot] } }));
  expect(onGive).toHaveBeenCalledWith(shot, undefined);
  await act(async () => fireEvent.drop(field, { dataTransfer: { files: [new File(["a"], "notes.md")], types: ["Files"] } }));
  await act(async () => fireEvent.change(screen.getByLabelText("Files to add"), { target: { files: [new File(["a"], "a.csv"), new File(["b"], "b.csv")] } }));
  expect(field.value).toBe("Look at");
  expect(screen.getByRole("button", { name: "Enlarge shot.png" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Remove a.csv" }));
  await act(async () => fireEvent.keyDown(field, { key: "Enter" }));
  expect(onSend).toHaveBeenCalledWith("Look at", [".fennec/shot.png", ".fennec/notes.md", ".fennec/b.csv"]);
  expect(screen.queryByRole("list", { name: "Files handed over" })).toBeNull();
});

test("a file goes alone, once it arrived", async () => {
  const { field, onGive, onSend } = setup();
  let arrive = (): void => undefined;
  onGive.mockReturnValue(new Promise((done) => { arrive = () => done({ place: "c_0a", file: handed("shot.png"), left: false }); }));
  await act(async () => fireEvent.paste(field, { clipboardData: { files: [new File(["png"], "shot.png")] } }));
  await act(async () => fireEvent.keyDown(field, { key: "Enter" }));
  expect(onSend).not.toHaveBeenCalled();
  await act(async () => arrive());
  await act(async () => fireEvent.keyDown(field, { key: "Enter" }));
  expect(onSend).toHaveBeenCalledWith("", [".fennec/shot.png"]);
});

test("a proposed request brings its files", async () => {
  const { field, onSend } = setup({ next: "Look", next_files: [handed("shot.png")] });
  await act(async () => fireEvent.keyDown(field, { key: "Tab" }));
  await act(async () => fireEvent.keyDown(field, { key: "Enter" }));
  expect(onSend).toHaveBeenCalledWith("Look", [".fennec/shot.png"]);
});

test("pasted words are left to the line", async () => {
  const { field, onGive } = setup();
  const pasted = fireEvent.paste(field, { clipboardData: { files: [] } });
  expect(pasted).toBe(true);
  expect(onGive).not.toHaveBeenCalled();
});

test("files handed for a session the user left go there together, and what is typed stays", async () => {
  const { field, onGive } = setup();
  onGive.mockResolvedValue({ place: "c_new", file: handed("shot.png"), left: true });
  fireEvent.change(field, { target: { value: "Look at" } });
  await act(async () => fireEvent.paste(field, { clipboardData: { files: [new File(["a"], "a.png"), new File(["b"], "b.png")] } }));
  expect(onGive.mock.calls.map(([, into]) => into)).toEqual([undefined, "c_new"]);
  expect([field.value, localStorage.getItem("draft c_new")]).toEqual(["Look at", null]);
  expect(JSON.parse(localStorage.getItem("files c_new") ?? "")).toHaveLength(2);
  fireEvent.change(field, { target: { value: "" } });
  localStorage.removeItem("files c_new");
});

test("a file that starts a session takes what was typed before it there", async () => {
  const { field, onGive } = setup();
  onGive.mockResolvedValue({ place: "c_new", file: handed("shot.png"), left: false });
  fireEvent.change(field, { target: { value: "Look at" } });
  await act(async () => fireEvent.paste(field, { clipboardData: { files: [new File(["png"], "shot.png")] } }));
  expect(localStorage.getItem("draft c_new")).toBe("Look at");
  expect(JSON.parse(localStorage.getItem("files c_new") ?? "")).toEqual([handed("shot.png")]);
  expect(localStorage.getItem("draft c_0a")).toBeNull();
  localStorage.removeItem("draft c_new");
  localStorage.removeItem("files c_new");
});

test("the notes left to a work can be sent at once, when they can", async () => {
  const { onHurry } = setup({ leave: "Noted.", can_hurry: true });
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Send now" })));
  expect(onHurry.mock.calls).toEqual([[]]);
});
