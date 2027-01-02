import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { getTree } from "../api/client";
import { makeBranch, makeEntry, makeTree } from "../testing-items";
import { Palette } from "./Palette";

vi.mock("../api/client");

const found = { at: 12, before: "before the ", word: "tax", after: "." };
const setup = async () => {
  vi.mocked(getTree).mockImplementation(async ({ find }) =>
    find === ""
      ? { ...makeTree([]), waiting: [makeEntry("c_1", { title: "Sort" })], lately: [makeEntry("c_2", { title: "Discount" })] }
      : makeTree([makeBranch("shop", find === "tax" ? [makeEntry("c_2", { title: "Sort", found }), makeEntry("c_3", { title: "The tax" })] : [])]),
  );
  const [onOpen, onClose, run] = [vi.fn<(id: string, at?: number) => void>(), vi.fn<() => void>(), vi.fn<() => void>()];
  await act(async () => void render(<Palette deeds={[{ name: "Factory", icon: "factory", run }]} onOpen={onOpen} onClose={onClose} />));
  const field = screen.getByRole("combobox");
  return {
    onOpen,
    onClose,
    run,
    type: (value: string) => act(async () => void fireEvent.change(field, { target: { value } })),
    press: (key: string) => fireEvent.keyDown(field, { key }),
    lines: () => screen.queryAllByRole("option").map((line) => line.querySelector("span")?.textContent),
  };
};

test("with nothing typed, it offers the screens, then what waits and what was said last", async () => {
  const { lines, press, onOpen, onClose } = await setup();
  expect(lines()).toEqual(["Factory", "Sort", "Discount"]);
  press("ArrowUp");
  press("Enter");
  expect(onOpen).toHaveBeenCalledWith("c_2", undefined);
  expect(onClose).toHaveBeenCalledOnce();
});

test("a session is found by its name first, else by what was said in it, and opens there", async () => {
  const { lines, type, press, onOpen } = await setup();
  await type(" tax ");
  expect(lines()).toEqual(["The tax", "Sortbefore the tax."]);
  press("ArrowDown");
  press("Enter");
  expect(onOpen).toHaveBeenCalledWith("c_2", 12);
});

test("a screen is found by its name, and nothing is done when nothing is found", async () => {
  const { type, press, run, onClose } = await setup();
  await type("zzz");
  expect(screen.getByRole("status").textContent).toBe("Nothing found");
  press("Enter");
  press("ArrowDown");
  expect(onClose).not.toHaveBeenCalled();
  await type("fact");
  press("Enter");
  expect(run).toHaveBeenCalledOnce();
});
