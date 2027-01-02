import { act, createEvent, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { keep, makeBranch, makeEntry, makeStem, makeTree } from "../testing-items";
import { SessionTree } from "./SessionTree";
import type { SessionTreeProps } from "./SessionTree";
import { useFolds } from "./useFolds";

const tree = makeTree([
  makeBranch("shop", [makeEntry("c_1")], "UI", [makeEntry("c_2")]),
  makeBranch("zoo", [makeEntry("c_3")]),
]);
const does = {
  other: null,
  onOpen: vi.fn<SessionTreeProps["onOpen"]>(),
  onBeside: vi.fn<SessionTreeProps["onBeside"]>(),
  onNew: vi.fn<SessionTreeProps["onNew"]>(),
  onArrange: vi.fn<SessionTreeProps["onArrange"]>(async () => undefined),
  onName: vi.fn<SessionTreeProps["onName"]>(async () => undefined),
  onRemove: vi.fn<SessionTreeProps["onRemove"]>(async () => undefined),
  onFile: vi.fn<SessionTreeProps["onFile"]>(async () => undefined),
  onUnder: vi.fn<SessionTreeProps["onUnder"]>(async () => undefined),
  keep,
};
beforeEach(() => vi.clearAllMocks());
/** The tree, with what is folded in it. */
function Folding(props: Omit<SessionTreeProps, "folds">) {
  return <SessionTree folds={useFolds()} {...props} />;
}
const show = (shown = tree) => render(<Folding tree={shown} current="c_2" {...does} />);
const line = (name: RegExp | string) => screen.getByRole("button", { name });

/** Drags a line over something, at this height, and drops it there. */
function drag(from: HTMLElement, to: HTMLElement, clientY = 0): void {
  const dataTransfer = { setData: () => undefined };
  fireEvent.dragStart(from, { dataTransfer });
  for (const kind of ["dragOver", "drop"] as const) {
    const event = createEvent[kind](to, { dataTransfer });
    // The page of the tests has no mouse events that hold a place.
    Object.defineProperty(event, "clientY", { value: clientY });
    fireEvent(to, event);
  }
}

test("a line opens its session and says its state in words", () => {
  show();
  fireEvent.click(line(/Finished.*Title of c_1/));
  expect(does.onOpen).toHaveBeenCalledWith("c_1", undefined);
  expect(document.querySelector("[aria-current]")?.textContent).toContain("Title of c_2");
});

test("a line opens its session beside with Ctrl or its button, and says at which side it is", async () => {
  render(<Folding tree={tree} current="c_2" {...does} other={{ id: "c_1", at: "right" }} />);
  const beside = line(/Finished.*Title of c_1.*On the right/);
  fireEvent.click(beside, { ctrlKey: true });
  fireEvent.click(screen.getAllByRole("button", { name: "Open beside" })[0]!);
  expect(does.onBeside.mock.calls).toEqual([["c_1"], ["c_1"]]);
  expect(does.onOpen).not.toHaveBeenCalled();
});

test("a folded branch stays folded and says what it holds, unless something is looked for", () => {
  const { unmount } = show();
  fireEvent.click(line("shop"));
  unmount();
  const { rerender } = show();
  expect(screen.queryByText("Title of c_1")).toBeNull();
  expect(screen.getByRole("region", { name: "shop" }).textContent).toBe("shop2");
  rerender(<Folding tree={{ ...tree, narrowed: true }} current={null} {...does} />);
  expect(screen.getByText("Title of c_1")).toBeTruthy();
});

test("a session is dropped in a group of its project, and nowhere else", () => {
  show();
  drag(line(/c_1/), line("UI"));
  expect(does.onFile).toHaveBeenLastCalledWith("c_1", "UI");
  drag(line(/c_2/), line("shop"));
  expect(does.onFile).toHaveBeenLastCalledWith("c_2", "");
  drag(line(/c_1/), line("zoo"));
  expect(does.onFile).toHaveBeenCalledTimes(2);
});

test("a session is dropped under another one, unless it has some under it", () => {
  const family = makeStem(makeEntry("c_4"), [makeEntry("c_5")]);
  show(makeTree([makeBranch("shop", [makeEntry("c_1"), family], "UI", [makeEntry("c_2")])]));
  drag(line(/c_1/), line(/Title of c_2/));
  expect(does.onUnder).toHaveBeenLastCalledWith("c_1", "c_2");
  drag(line(/c_1/), line(/Title of c_5/));
  expect(does.onUnder).toHaveBeenLastCalledWith("c_1", "c_4");
  drag(line(/Title of c_5/), line("shop"));
  expect(does.onFile).toHaveBeenLastCalledWith("c_5", "");
  expect(does.onUnder).toHaveBeenCalledTimes(2);
  drag(line(/Finished.*Title of c_4/), line(/Title of c_2/));
  expect(does.onFile).toHaveBeenLastCalledWith("c_4", "UI");
  expect(does.onUnder).toHaveBeenCalledTimes(2);
});

test("a session folds what is under it and says what waits there", () => {
  show(makeTree([makeBranch("shop", [makeStem(makeEntry("c_4"), [makeEntry("c_5")], { you: 1 })])]));
  const fold = line("Sessions under Title of c_4");
  fireEvent.click(fold);
  expect(screen.queryByText("Title of c_5")).toBeNull();
  expect(line(/Finished.*Title of c_4/).textContent).toContain("1 for you");
  fireEvent.click(fold);
  expect(screen.getByText("Title of c_5")).toBeTruthy();
});

test("an answer the user has not seen says so on its line, and on what is folded over it", () => {
  const standing = { ...makeEntry("c_5").standing, tone: "new", sign: "answer", label: "New answer" } as const;
  show(makeTree([makeBranch("shop", [makeStem(makeEntry("c_4"), [makeEntry("c_5", { standing })], { unseen: 1 })])]));
  expect(line(/New answer.*Title of c_5/).textContent).toContain("new");
  fireEvent.click(line("Sessions under Title of c_4"));
  expect(line(/Finished.*Title of c_4/).textContent).toContain("1 new");
});

test("a project goes beside another one, with the mouse and with the keys", () => {
  show();
  drag(line("zoo"), line("UI"), -1);
  expect(does.onArrange).toHaveBeenLastCalledWith("projects/place", { key: "/home/me/zoo", beside: "/home/me/shop", after: false });
  drag(line("shop"), line("zoo"), 1);
  expect(does.onArrange).toHaveBeenLastCalledWith("projects/place", { key: "/home/me/shop", beside: "/home/me/zoo", after: true });
  fireEvent.keyDown(line("zoo"), { key: "ArrowUp", altKey: true });
  expect(does.onArrange).toHaveBeenLastCalledWith("projects/place", { key: "/home/me/zoo", beside: "/home/me/shop", after: false });
  fireEvent.keyDown(line("zoo"), { key: "ArrowDown", altKey: true });
  expect(does.onArrange).toHaveBeenCalledTimes(3);
});

test("a group is named in place, and a refused name stays to be corrected", async () => {
  show();
  fireEvent.click(line("New group in shop"));
  const field = screen.getByRole("textbox", { name: "Group name" });
  fireEvent.change(field, { target: { value: " ui " } });
  does.onName.mockRejectedValueOnce(new Error("this project already has a group with this name"));
  await act(async () => void fireEvent.keyDown(field, { key: "Enter" }));
  expect(screen.getByRole("alert").textContent).toContain("already has a group");
  fireEvent.change(field, { target: { value: "API" } });
  await act(async () => void fireEvent.keyDown(field, { key: "Enter" }));
  expect(does.onName).toHaveBeenLastCalledWith("groups", { project: "/home/me/shop", name: "API" });
  expect(screen.queryByRole("textbox")).toBeNull();
});

test("a group is renamed, or left as it is with Escape", async () => {
  show();
  fireEvent.click(line("Rename UI"));
  fireEvent.keyDown(screen.getByRole("textbox"), { key: "Escape" });
  expect(does.onName).not.toHaveBeenCalled();
  fireEvent.click(line("Rename UI"));
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Screens" } });
  await act(async () => void fireEvent.blur(screen.getByRole("textbox")));
  expect(does.onName).toHaveBeenCalledExactlyOnceWith("groups/rename", { project: "/home/me/shop", name: "UI", to: "Screens" });
});

test("a branch is pinned, a group removed, a session started in it", () => {
  show();
  fireEvent.click(line("Keep zoo at the top"));
  expect(does.onArrange).toHaveBeenLastCalledWith("projects/pin", { key: "/home/me/zoo", on: true });
  fireEvent.click(line(/Remove the group UI/));
  expect(does.onArrange).toHaveBeenLastCalledWith("groups/remove", { project: "/home/me/shop", name: "UI" });
  fireEvent.click(line("New session in UI"));
  expect(does.onNew).toHaveBeenCalledWith({ folder: "/home/me/shop", label: "shop", group: "UI" });
});

test("a project goes to the archive and back, unless one of its sessions works", () => {
  const held = { ...makeBranch("zoo", [makeEntry("c_3")]), leaving: { held: "One of its sessions is under way", loss: "" } };
  const away = { ...makeBranch("old", [makeEntry("c_4")]), archived: true };
  show(makeTree([makeBranch("shop", [makeEntry("c_1")]), held, away]));
  fireEvent.click(line("Archive shop"));
  expect(does.onArrange).toHaveBeenLastCalledWith("projects/archive", { key: "/home/me/shop", on: true });
  expect(line("Archive zoo").hasAttribute("disabled")).toBe(true);
  fireEvent.click(line("Take old out of the archive"));
  expect(does.onArrange).toHaveBeenLastCalledWith("projects/archive", { key: "/home/me/old", on: false });
});

test("a project is removed once its loss was read, and not while one of its sessions works", async () => {
  const held = { ...makeBranch("zoo", [makeEntry("c_3")]), leaving: { held: "One of its sessions is under way", loss: "" } };
  show(makeTree([makeBranch("shop", [makeEntry("c_1")]), held]));
  expect(line("Remove zoo from Fennec").hasAttribute("disabled")).toBe(true);
  fireEvent.click(line("Remove shop from Fennec"));
  expect(screen.getByText("It goes with its sessions.")).toBeTruthy();
  expect(does.onRemove).not.toHaveBeenCalled();
  await act(async () => void fireEvent.click(line("Remove")));
  expect(does.onRemove).toHaveBeenCalledExactlyOnceWith("/home/me/shop");
});

test("a project shows what it took, once asked", () => {
  const time = { name: "Time", icon: "clock" as const, total: "33 min", parts: [{ kind: "you" as const, name: "You", amount: "22 min", width: 67 }] };
  const shop = { ...makeBranch("shop", [makeEntry("c_1")]), spent: { counts: [time], foot: "All of it." } };
  show(makeTree([shop, makeBranch("zoo", [makeEntry("c_2")])]));
  expect(screen.queryByText("33 min")).toBeNull();
  expect(screen.queryByRole("button", { name: "Time and tokens of zoo" })).toBeNull();
  fireEvent.click(line("Time and tokens of shop"));
  for (const words of ["33 min", "22 min", "All of it."]) expect(screen.getByText(words)).toBeTruthy();
});

test("a line shows the words that were found, and opens its session there", () => {
  const found = { at: 12.5, before: "…une recette de ", word: "Crêpes", after: " au sucre" };
  show(makeTree([makeBranch("shop", [makeEntry("c_1", { found })])]));
  expect(document.querySelector(".leaf__more")?.textContent).toBe("…une recette de Crêpes au sucre");
  expect(document.querySelector("mark")?.textContent).toBe("Crêpes");
  fireEvent.click(line(/Title of c_1/));
  expect(does.onOpen).toHaveBeenCalledWith("c_1", 12.5);
});

test("a session that waits says for what, unless words were found in it", () => {
  const found = { at: 1, before: "", word: "blue", after: "" };
  show(makeTree([makeBranch("shop", [makeEntry("c_1", { hint: "Which colour?" }), makeEntry("c_2", { hint: "Which size?", found }), makeEntry("c_3")])]));
  expect([...document.querySelectorAll(".leaf__more")].map((one) => one.textContent)).toEqual(["Which colour?", "blue"]);
});

test("old sessions are folded until they are asked for, the open one aside", () => {
  const old = (id: string) => ({ ...makeStem(makeEntry(id)), older: true });
  const shown = makeTree([makeBranch("shop", [makeEntry("c_1"), old("c_2"), old("c_3"), old("c_4")])]);
  const { unmount } = show(shown);
  expect(screen.getByText("Title of c_2")).toBeTruthy();
  expect(screen.queryByText("Title of c_3")).toBeNull();
  fireEvent.click(line("3 older"));
  expect(screen.getByText("Title of c_3")).toBeTruthy();
  unmount();
  show(shown);
  expect(screen.getByText("Title of c_4")).toBeTruthy();
  fireEvent.click(line("3 older"));
  expect(screen.queryByText("Title of c_4")).toBeNull();
});
