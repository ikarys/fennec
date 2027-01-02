import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { makeBranch, makeEntry, makeTree } from "../testing-items";
import { SessionTree } from "../tree/SessionTree";
import type { Care } from "../api/types";
import type { Keep } from "./SessionActs";

const nothing = async (): Promise<undefined> => undefined;

function show(care: Partial<Care> = {}) {
  const keep = { archive: vi.fn<Keep["archive"]>(nothing), remove: vi.fn<Keep["remove"]>(nothing), rename: vi.fn<Keep["rename"]>(nothing) };
  const entry = makeEntry("c_1", { care: { archived: false, held: "", loss: "2 files go with it.", ...care } });
  render(
    <SessionTree
      tree={makeTree([makeBranch("shop", [entry])])}
      folds={{ has: () => false, fold: () => undefined, foldAll: () => undefined }}
      current={null}
      other={null}
      onOpen={vi.fn<() => void>()}
      onBeside={vi.fn<() => void>()}
      onNew={vi.fn<() => void>()}
      onArrange={nothing}
      onName={nothing}
      onRemove={nothing}
      onFile={nothing}
      onUnder={nothing}
      keep={keep}
    />,
  );
  return keep;
}
const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

test("a session is deleted only once what is lost was read", async () => {
  const keep = show();
  press("Delete");
  expect(screen.getByRole("dialog").textContent).toContain("2 files go with it.");
  expect(keep.remove).not.toHaveBeenCalled();
  fireEvent.click(screen.getAllByRole("button", { name: "Delete" }).at(-1) as HTMLElement);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(keep.remove).toHaveBeenCalledWith("c_1");
});

test("a session is named in its line", async () => {
  const keep = show();
  press("Rename");
  const field = screen.getByRole("textbox", { name: "Session name" });
  fireEvent.change(field, { target: { value: "The door" } });
  fireEvent.keyDown(field, { key: "Enter" });
  await waitFor(() => expect(screen.queryByRole("textbox")).toBeNull());
  expect(keep.rename).toHaveBeenCalledWith("c_1", "The door");
});

test("a session goes to the archive and back, unless it works", () => {
  const keep = show();
  press("Archive");
  expect(keep.archive).toHaveBeenLastCalledWith("c_1", true);
});

test("one from the archive says so and can come back", () => {
  const keep = show({ archived: true });
  expect(screen.getByRole("img", { name: "Archived" })).toBeTruthy();
  press("Take out of the archive");
  expect(keep.archive).toHaveBeenLastCalledWith("c_1", false);
});

test("one that works is left alone, and says why", () => {
  show({ held: "It is under way" });
  const act = screen.getByRole<HTMLButtonElement>("button", { name: "Delete" });
  expect([act.disabled, act.title]).toEqual([true, "Delete. It is under way"]);
});
