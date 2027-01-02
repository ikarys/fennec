import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { Message, Offer } from "../api/types";
import type { Keeping } from "../commands/KeepDialog";
import { makeLine } from "../testing-items";
import { Said } from "./Said";
import type { GoBack } from "./Said";

const keeping = { project: true, save: vi.fn<Keeping["save"]>().mockResolvedValue("/page") };

/** A request with everything one can do with it. */
const show = (warning = "") => {
  const offers: Offer[] = [
    { kind: "copy", warning: "" },
    { kind: "keep", warning: "" },
    { kind: "fork", warning: "" },
    { kind: "edit", warning },
    { kind: "replay", warning },
  ];
  const message: Message = { role: "user", by: null, text: "Do it", files: [], command: "", prompt: [], work: null, time: "", speed: "", at: 7, failed: false, detail: "", summed: false, note: "", offers, keeps: [] };
  const goBack = {
    replay: vi.fn<GoBack["replay"]>().mockResolvedValue(true),
    fork: vi.fn<GoBack["fork"]>().mockResolvedValue(undefined),
    askFirst: vi.fn<GoBack["askFirst"]>().mockResolvedValue(undefined),
    files: vi.fn<GoBack["files"]>(), restore: vi.fn<GoBack["restore"]>(),
    plan: vi.fn<GoBack["plan"]>().mockResolvedValue(undefined),
    keepFact: vi.fn<GoBack["keepFact"]>().mockResolvedValue(true),
  };
  render(<Said message={message} goBack={goBack} keeping={keeping} />);
  return goBack;
};
const press = (name: string) => act(async () => fireEvent.click(screen.getByRole("button", { name })));
const field = () => screen.getByRole("textbox", { name: "Edit the request" });

test("a summary of the conversation is one line, with the summary to unfold", async () => {
  const work = { summary: [{ text: "1 step", tone: "plain" as const }], rows: [makeLine({ what: "Summed up", on: "" })] };
  const text = "Summed up: 159k → 9.3k tokens";
  const message: Message = { role: "system", by: null, text, files: [], command: "", prompt: [], work, time: "", speed: "", at: 7, failed: false, detail: "", summed: true, note: "", offers: [], keeps: [] };
  const { container } = render(<Said message={message} goBack={{ replay: async () => true, fork: async () => undefined, askFirst: async () => undefined, plan: async () => undefined, files: () => undefined, restore: async () => undefined, keepFact: async () => true }} keeping={keeping} />);
  expect(container.querySelector(".said--summed > p")?.textContent).toBe(text);
  await press("1 step");
  expect(screen.getByText("Summed up")).toBeTruthy();
});

test("a message is copied, and that is said", async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  vi.stubGlobal("navigator", { clipboard: { writeText } });
  show();
  await press("Copy");
  expect(writeText).toHaveBeenCalledWith("Do it");
  expect(screen.getByRole("button", { name: "Copied" })).toBeTruthy();
  vi.unstubAllGlobals();
});

test("a fork and a replay name their message", async () => {
  const { fork, replay } = show();
  await press("Fork into a new session");
  await press("Ask again");
  expect(fork).toHaveBeenCalledWith(7);
  expect(replay).toHaveBeenCalledWith(7);
});

test("what a replay drops is said before", async () => {
  const { replay } = show("This drops the 2 requests below.");
  await press("Ask again");
  expect(replay).not.toHaveBeenCalled();
  expect(screen.getByText("This drops the 2 requests below.")).toBeTruthy();
  await press("Drop and ask again");
  expect(replay).toHaveBeenCalledWith(7);
});

test("a request is written again in its place", async () => {
  const { replay } = show("This drops the 2 requests below.");
  await press("Edit and ask again");
  expect(screen.getByText("This drops the 2 requests below.")).toBeTruthy();
  fireEvent.change(field(), { target: { value: " Do that " } });
  await act(async () => fireEvent.keyDown(field(), { key: "Enter" }));
  expect(replay).toHaveBeenCalledWith(7, "Do that", []);
  expect(screen.queryByRole("textbox")).toBeNull();
});

test("an edit that is refused keeps its words, and Escape leaves the request as it was", async () => {
  const { replay } = show();
  replay.mockResolvedValue(false);
  await press("Edit and ask again");
  fireEvent.change(field(), { target: { value: "Other" } });
  await press("Send");
  expect(field()).toHaveProperty("value", "Other");
  fireEvent.keyDown(field(), { key: "Escape" });
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(screen.getByText("Do it")).toBeTruthy();
});

test("a failure shows how to ask again, without pointing at it", async () => {
  const replay = vi.fn<GoBack["replay"]>().mockResolvedValue(true);
  const failure = (offers: Offer[]): Message => ({ role: "system", by: null, text: "no memory", files: [], command: "", prompt: [], work: null, time: "", speed: "", at: 8, failed: true, detail: "", summed: false, note: "", offers, keeps: [] });
  const goBack: GoBack = { replay, fork: async () => undefined, askFirst: async () => undefined, plan: async () => undefined, files: () => undefined, restore: async () => undefined, keepFact: async () => true };
  const { rerender } = render(<Said message={failure([{ kind: "replay", warning: "" }])} goBack={goBack} keeping={keeping} />);
  expect(screen.getByRole("alert").textContent).toContain("no memory");
  expect(screen.queryByRole("group")).toBeNull();
  await press("Ask again");
  expect(replay).toHaveBeenCalledWith(8);
  rerender(<Said message={failure([])} goBack={goBack} keeping={keeping} />);
  expect(screen.queryByRole("button")).toBeNull();
  expect(screen.queryByText("Details")).toBeNull();
  const plan = vi.fn<GoBack["plan"]>().mockResolvedValue(undefined);
  rerender(<Said message={{ ...failure([{ kind: "plan", warning: "" }]), detail: "no JSON object" }} goBack={{ ...goBack, plan }} keeping={keeping} />);
  expect(screen.getByRole("alert").textContent, "what the program said is apart").toBe("no memory");
  expect(screen.getByText("no JSON object")).toBeTruthy();
  await press("Plan again");
  expect(plan).toHaveBeenCalledOnce();
});

test("an answer says what was done, how long it took and how fast it was written", () => {
  const work = { summary: [{ text: "1 step", tone: "plain" } as const], rows: [makeLine()] };
  const answer: Message = { role: "agent", by: null, text: "Done.", files: [], command: "", prompt: [], work, time: "12 s", speed: "80 tokens/s", at: 9, failed: false, detail: "", summed: false, note: "", offers: [], keeps: [] };
  const goBack: GoBack = { replay: async () => true, fork: async () => undefined, askFirst: async () => undefined, plan: async () => undefined, files: () => undefined, restore: async () => undefined, keepFact: async () => true };
  const { container, rerender } = render(<Said message={answer} goBack={goBack} keeping={keeping} />);
  expect(container.textContent).toBe("1 stepDone.12 s80 tokens/s");
  fireEvent.click(screen.getByRole("button", { name: "1 step" }));
  expect(screen.getByRole("button", { name: /Ran make/ })).toBeTruthy();
  // It only led to a plan: nothing was said.
  rerender(<Said message={{ ...answer, text: "" }} goBack={goBack} keeping={keeping} />);
  expect(container.textContent).not.toContain("tokens/s");
});

test("what was read on the way says so", () => {
  const message: Message = { role: "user", by: null, text: "in blue", files: [], command: "", prompt: [], work: null, time: "", speed: "", at: 9, failed: false, detail: "", summed: false, note: "read while it worked", offers: [], keeps: [] };
  render(<Said message={message} goBack={{ replay: async () => true, fork: async () => undefined, askFirst: async () => undefined, plan: async () => undefined, files: () => undefined, restore: async () => undefined, keepFact: async () => true }} keeping={keeping} />);
  expect(screen.getByText("read while it worked")).toBeTruthy();
});

test("a request becomes a command", async () => {
  show();
  await press("Make it a command");
  expect(screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Prompt" }).value).toBe("Do it\n\n$ARGUMENTS");
  fireEvent.change(screen.getByRole("textbox", { name: "Name" }), { target: { value: "page" } });
  await press("Save");
  expect(keeping.save).toHaveBeenCalledWith({ name: "page", what: "", text: "Do it\n\n$ARGUMENTS", scope: "project" });
  expect(screen.getByRole("dialog").textContent).toContain("Type /page to use it");
});

test("a command shows its name, and what the model received", () => {
  const prompt = [{ text: "Find the cause of: ", typed: false }, { text: "the total", typed: true }];
  const message: Message = { role: "user", by: null, text: "/fix the total", files: [], command: "/fix", prompt, work: null, time: "", speed: "", at: 7, failed: false, detail: "", summed: false, note: "", offers: [], keeps: [] };
  const { container } = render(<Said message={message} goBack={{ replay: async () => true, fork: async () => undefined, askFirst: async () => undefined, plan: async () => undefined, files: () => undefined, restore: async () => undefined, keepFact: async () => true }} keeping={keeping} />);
  expect(container.querySelector(".said__line p")?.textContent).toBe("/fix the total");
  expect(container.querySelector(".said__command")?.textContent).toBe("/fix");
  expect(container.querySelector("details")?.textContent).toContain("Find the cause of: the total");
  expect(container.querySelector("mark")?.textContent).toBe("the total");
});

test("the files of a request show with it, and go or not with its new words", async () => {
  const handed = (name: string) => ({ path: `.fennec/${name}`, name, kind: "file" as const });
  const offers: Offer[] = [{ kind: "edit", warning: "" }];
  const message: Message = { role: "user", by: null, text: "", files: [handed("a.csv"), handed("b.csv")], command: "", prompt: [], work: null, time: "", speed: "", at: 7, failed: false, detail: "", summed: false, note: "", offers, keeps: [] };
  const replay = vi.fn<GoBack["replay"]>().mockResolvedValue(true);
  render(<Said message={message} goBack={{ replay, fork: async () => undefined, askFirst: async () => undefined, plan: async () => undefined, files: () => undefined, restore: async () => undefined, keepFact: async () => true }} keeping={keeping} />);
  expect(screen.getByText("a.csv")).toBeTruthy();
  await press("Edit and ask again");
  await press("Remove a.csv");
  await press("Send");
  expect(replay).toHaveBeenCalledWith(7, "", [".fennec/b.csv"]);
});

test("files that went alone say how to be asked again", async () => {
  const askFirst = vi.fn<GoBack["askFirst"]>().mockResolvedValue(undefined);
  const message: Message = { role: "system", by: null, text: "2 files put in ~/shop, without asking", files: [], command: "", prompt: [], work: null, time: "", speed: "", at: 7, failed: false, detail: "", summed: false, note: "", offers: [{ kind: "ask_first", warning: "" }], keeps: [] };
  render(<Said message={message} goBack={{ replay: async () => true, fork: async () => undefined, askFirst, plan: async () => undefined, files: () => undefined, restore: async () => undefined, keepFact: async () => true }} keeping={keeping} />);
  await press("Ask me again");
  expect(askFirst).toHaveBeenCalled();
});

test("what was just dropped is brought back", async () => {
  const restore = vi.fn<GoBack["restore"]>().mockResolvedValue(undefined);
  const message: Message = { role: "system", by: null, text: "Its changes are gone.", files: [], command: "", prompt: [], work: null, time: "", speed: "", at: 7, failed: false, detail: "", summed: false, note: "", offers: [{ kind: "restore", warning: "" }], keeps: [] };
  render(<Said message={message} goBack={{ replay: async () => true, fork: async () => undefined, askFirst: async () => undefined, plan: async () => undefined, files: () => undefined, restore, keepFact: async () => true }} keeping={keeping} />);
  await press("Undo");
  expect(restore).toHaveBeenCalled();
});

test("what an answer proposes to keep is under it, even when it says nothing else", async () => {
  const keepFact = vi.fn<GoBack["keepFact"]>().mockResolvedValue(true);
  const keeps = [{ place: "me", label: "you", text: "Short answers", kept: false }];
  const message: Message = { role: "agent", by: null, text: "", files: [], command: "", prompt: [], work: null, time: "", speed: "", at: 7, failed: false, detail: "", summed: false, note: "", offers: [], keeps };
  render(<Said message={message} goBack={{ replay: async () => true, fork: async () => undefined, askFirst: async () => undefined, plan: async () => undefined, files: () => undefined, restore: async () => undefined, keepFact }} keeping={keeping} />);
  await press("Keep");
  expect(keepFact).toHaveBeenCalledWith(7, "Short answers", { place: "me", text: "Short answers" });
});

test("an answer says who gave it, when it is not the agent of the session", () => {
  const by = { name: "Plan", face: "triangular-ruler", hue: 1 };
  const message: Message = { role: "agent", by, text: "Two ways.", files: [], command: "", prompt: [], work: null, time: "", speed: "", at: 7, failed: false, detail: "", summed: false, note: "", offers: [], keeps: [] };
  const goBack = { replay: vi.fn<GoBack["replay"]>(), fork: vi.fn<GoBack["fork"]>(), askFirst: vi.fn<GoBack["askFirst"]>(), plan: vi.fn<GoBack["plan"]>(), files: vi.fn<GoBack["files"]>(), restore: vi.fn<GoBack["restore"]>(), keepFact: vi.fn<GoBack["keepFact"]>() };
  render(<Said message={message} goBack={goBack} keeping={keeping} />);
  expect(screen.getByText("Plan")).toBeTruthy();
});
