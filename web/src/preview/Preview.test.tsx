import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { getApp } from "../api/client";
import type { AppView, Page } from "../api/types";
import { makeBoard, makePage } from "../testing-items";
import { Preview } from "./Preview";
import type { PreviewProps } from "./Preview";

vi.mock("../api/client");

const server: Page = { ...makePage("preview.sh"), kind: "app", loss: "" };
const picture: Page = { ...makePage("logo.png"), kind: "picture" };
const onPick = vi.fn<PreviewProps["onPick"]>();
const onReload = vi.fn<PreviewProps["onReload"]>();
const onReveal = vi.fn<PreviewProps["onReveal"]>().mockResolvedValue(undefined);
const onRun = vi.fn<PreviewProps["onRun"]>();
const onDelete = vi.fn<PreviewProps["onDelete"]>();
const onClose = vi.fn<PreviewProps["onClose"]>();
const does = { held: "", onPick, onReload, onDelete, onClose, onReveal, onRun };
const show = (current: Page | null, app: AppView | null = null) =>
  render(
    <Preview
      id="c_0a"
      view={current && { path: current.path, url: current.url, version: "1", asked: 1 }}
      pages={[server, makePage("a.html"), picture]}
      app={app}
      {...does}
    />,
  );
const press = (name: string | RegExp) => act(async () => fireEvent.click(screen.getByRole("button", { name })));
const frame = () => screen.queryByTitle("Page made by the agent");

beforeEach(() => {
  localStorage.clear();
  onRun.mockResolvedValue(undefined);
  vi.mocked(getApp).mockResolvedValue({ state: "running", port: 41000, output: "listening" });
});

test("everything there is stands in the list, one kind at a time on demand", async () => {
  show(makePage("a.html"));
  await press(/^logo.png/);
  expect(onPick).toHaveBeenCalledWith("logo.png");
  await press("Pictures");
  expect(screen.queryByRole("button", { name: /^The app/ })).toBeNull();
  expect(screen.getByRole("button", { name: /^logo.png/ })).toBeTruthy();
});

test("nothing is opened before it is picked: neither a page, a picture nor the server", async () => {
  show(null, { state: "stopped", port: 41000, output: "" });
  expect(frame()).toBeNull();
  expect(screen.queryByAltText("logo.png")).toBeNull();
  expect(screen.queryByRole("button", { name: /Reload|Restart|Start it|file explorer/ })).toBeNull();
  await press(/^logo.png/);
  expect(onPick).toHaveBeenCalledWith("logo.png");
});

test("the list is laid out as icons on demand, and stays so", async () => {
  const { container, unmount } = show(picture);
  const large = () => container.ownerDocument.querySelector(".shelf__list--large");
  expect(large()).toBeNull();
  await press("Large icons");
  expect(large()).not.toBeNull();
  unmount();
  show(picture);
  expect(large()).not.toBeNull();
  await press("Narrow list");
  expect(large()).toBeNull();
  expect(screen.queryByRole("group", { name: "Show the files as" })).toBeNull();
});

test("a server that runs says where, shows its output, and is stopped or restarted", async () => {
  show(server, { state: "running", port: 41000, output: "" });
  expect(screen.getByText("Running on :41000")).toBeTruthy();
  await press("Output of the server");
  expect(screen.getByText("listening")).toBeTruthy();
  await press("Stop");
  await press("Restart the server");
  expect(onRun.mock.calls).toEqual([["stop"], ["restart"]]);
  expect(onReload).toHaveBeenCalledOnce();
});

test("a stopped server is not opened by itself: its page would start it", async () => {
  show(server, { state: "stopped", port: 41000, output: "bye" });
  expect(frame()).toBeNull();
  await press("Start it");
  expect(onRun).toHaveBeenCalledWith("restart");
});

test("what is looked at is shown in the file explorer", async () => {
  show(picture);
  await press("Show in the file explorer");
  expect(onReveal).toHaveBeenCalledWith("logo.png");
});

test("a picture is shown as one", () => {
  show(picture);
  expect(screen.getByAltText("logo.png")).toBeTruthy();
  expect(frame()).toBeNull();
});

test("the list is put in another order, and stays so", async () => {
  const files = [{ ...makePage("b/shot-10.png"), at: 5 }, { ...makePage("shot-9.png"), at: 9 }, { ...makePage("a/shot-10.png"), at: 7 }];
  const list = () =>
    render(<Preview id="c_0a" view={{ path: "shot-9.png", url: "/shot-9.png", version: "1", asked: 1 }} pages={files} app={null} {...does} />);
  const names = () => [...document.querySelectorAll(".shelf__item bdi")].map((name) => name.textContent);
  const pick = (value: string) => fireEvent.change(screen.getByRole("combobox", { name: "Order of the list" }), { target: { value } });
  const { unmount } = list();
  expect(names()).toEqual(["b/shot-10.png", "shot-9.png", "a/shot-10.png"]);
  pick("newest");
  expect(names()).toEqual(["shot-9.png", "a/shot-10.png", "b/shot-10.png"]);
  pick("oldest");
  expect(names()).toEqual(["b/shot-10.png", "a/shot-10.png", "shot-9.png"]);
  pick("name");
  unmount();
  list();
  expect(names()).toEqual(["shot-9.png", "a/shot-10.png", "b/shot-10.png"]);
});

test("the arrows go through the files as they are listed, past the server, and leave the sessions alone", async () => {
  const files = [makePage("a.html"), server, picture];
  const sessions = vi.fn<(event: Event) => void>();
  document.addEventListener("keydown", sessions);
  const page = (path: string) => <Preview id="c_0a" view={{ path, url: `/${path}`, version: "1", asked: 1 }} pages={files} app={null} {...does} />;
  onPick.mockClear();
  const { rerender } = render(page("a.html"));
  const item = (name: RegExp) => screen.getByRole("button", { name });
  fireEvent.keyDown(item(/^a.html/), { key: "ArrowDown" });
  expect(onPick.mock.calls).toEqual([["logo.png"]]);
  expect(document.activeElement).toBe(item(/^logo.png/));
  rerender(page("logo.png"));
  fireEvent.keyDown(screen.getByAltText("logo.png"), { key: "ArrowDown" });
  expect(onPick).toHaveBeenCalledOnce();
  fireEvent.keyDown(screen.getByAltText("logo.png"), { key: "ArrowUp" });
  expect(onPick.mock.calls).toEqual([["logo.png"], ["a.html"]]);
  expect(sessions).not.toHaveBeenCalled();
  fireEvent.keyDown(screen.getByRole("combobox", { name: "Order of the list" }), { key: "ArrowDown" });
  expect(onPick).toHaveBeenCalledTimes(2);
  document.removeEventListener("keydown", sessions);
});

test("files are deleted one after the other, once each loss was read, and never the server", async () => {
  onPick.mockClear();
  const page = (path: string, ...files: Page[]) => <Preview id="c_0a" view={{ path, url: `/${path}`, version: "1", asked: 1 }} pages={[server, ...files]} app={null} {...does} />;
  const looked = () => document.querySelector('.shelf__item[aria-pressed="true"]')!;
  const remove = async () => {
    fireEvent.keyDown(looked(), { key: "Delete" });
    expect(screen.getByText("It goes from the copy of the agent.")).toBeTruthy();
    await act(async () => void fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Delete" })));
    expect(screen.queryByRole("dialog")).toBeNull();
  };
  const { rerender } = render(page("a.html", makePage("a.html"), picture));
  onDelete.mockResolvedValueOnce(false);
  await remove();
  expect([onPick.mock.calls, onClose.mock.calls]).toEqual([[], []]);
  onDelete.mockResolvedValue(true);
  await remove();
  expect(onDelete).toHaveBeenLastCalledWith("a.html");
  expect(onPick.mock.calls).toEqual([["logo.png"]]);
  expect(document.activeElement).toBe(screen.getByRole("button", { name: /^logo.png/ }));
  rerender(page("logo.png", picture));
  await remove();
  expect(onClose).toHaveBeenCalledOnce();
  rerender(page("preview.sh"));
  expect(screen.queryByTitle("Delete")).toBeNull();
});

test("any file is deleted from its own line, and what is looked at stays", async () => {
  onPick.mockClear();
  onClose.mockClear();
  onDelete.mockReset().mockResolvedValue(true);
  show(picture);
  const line = screen.getByRole("button", { name: /^a.html/ }).parentElement!;
  expect(within(screen.getByRole("button", { name: /^The app/ }).parentElement!).queryByTitle("Delete")).toBeNull();
  fireEvent.click(within(line).getByTitle("Delete"));
  const dialog = screen.getByRole("dialog", { name: "Delete “a.html”?" });
  // A key pressed in the question does not change what it is about.
  fireEvent.keyDown(dialog, { key: "Delete" });
  await act(async () => void fireEvent.click(within(dialog).getByRole("button", { name: "Delete" })));
  expect(onDelete.mock.calls).toEqual([["a.html"]]);
  expect(screen.queryByRole("dialog")).toBeNull();
  expect([onPick.mock.calls, onClose.mock.calls]).toEqual([[], []]);
});

test("nothing is deleted while it is held, by the key or by the line; the narrow list has it in the bar", async () => {
  const held = "Stop the work first";
  render(<Preview id="c_0a" view={{ path: "logo.png", url: "/logo.png", version: "1", asked: 1 }} pages={[picture]} app={null} {...does} held={held} />);
  fireEvent.keyDown(screen.getByAltText("logo.png"), { key: "Delete" });
  expect(screen.queryByRole("dialog")).toBeNull();
  const bin = () => screen.getByTitle<HTMLButtonElement>(`Delete. ${held}`);
  expect([bin().disabled, bin().closest(".shelf__line") !== null]).toEqual([true, true]);
  await press("Narrow list");
  expect(bin().closest(".preview__bar")).not.toBeNull();
});

test("the screens of a mock-up stand side by side, and one is opened alone to be used", async () => {
  onPick.mockClear();
  const board = makeBoard("home", "basket");
  const [home] = board.board!.screens;
  const look = (path: string) => <Preview id="c_0a" view={{ path, url: "", version: "1", asked: 1 }} pages={[board, picture]} app={null} {...does} />;
  const { rerender } = render(look(board.path));
  const seen = await screen.findByTitle("home");
  expect(seen.getAttribute("sandbox")).not.toContain("allow-modals");
  expect(screen.getByTitle("basket")).toBeTruthy();
  expect(screen.getByText("Dark")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /All screens|file explorer/ })).toBeNull();
  await press("Open home");
  expect(onPick).toHaveBeenLastCalledWith(home!.path);

  rerender(look(home!.path));
  expect(screen.getByTitle("home").getAttribute("sandbox")).toContain("allow-modals");
  expect(screen.queryByTitle("basket")).toBeNull();
  expect(screen.getByText("Shop / home")).toBeTruthy();
  expect(document.querySelector('.shelf__item[aria-pressed="true"]')!.textContent).toContain("Shop");
  await press("All screens");
  expect(onPick).toHaveBeenLastCalledWith(board.path);
});

test("only the screens that changed are loaded again", async () => {
  const look = (at: number) => {
    const board = makeBoard("home", "basket");
    board.board!.screens[0]!.at = at;
    return <Preview id="c_0a" view={{ path: board.path, url: "", version: `${at}`, asked: 1 }} pages={[board]} app={null} {...does} />;
  };
  const { rerender } = render(look(1));
  const [home, basket] = [await screen.findByTitle("home"), screen.getByTitle("basket")];
  rerender(look(2));
  expect(screen.getByTitle("home")).not.toBe(home);
  expect(screen.getByTitle("basket")).toBe(basket);
});
