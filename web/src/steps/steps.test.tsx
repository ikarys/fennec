import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/client";
import type { Detail, WorkRow } from "../api/step-types";
import { makeLine } from "../testing-items";
import { SessionContext } from "./session";
import { StepRows } from "./StepRows";

vi.mock("../api/client");

const detail = (changes: Partial<Detail> = {}): Detail => ({ title: "make all", form: "output", text: "built", ...changes });
beforeEach(() => {
  vi.mocked(api.getStep).mockReset().mockResolvedValue(detail());
});
const rows = (...all: WorkRow[]) => (
  <SessionContext value="c_1">
    <StepRows rows={all} live />
  </SessionContext>
);
/** Shows these lines; gives what shows others in their place. */
const show = async (...all: WorkRow[]) => {
  const shown = await act(async () => render(rows(...all)));
  return { text: () => shown.container.textContent ?? "", change: (...next: WorkRow[]) => act(async () => shown.rerender(rows(...next))) };
};
const press = (name: RegExp) => act(async () => fireEvent.click(screen.getByRole("button", { name })));

test("a step is one line, its detail is read when it is opened", async () => {
  const page = await show(makeLine({ gives: [{ text: "+3", tone: "new" }] }));
  expect(page.text()).toBe("Ran make+31.2 s");
  expect(api.getStep).not.toHaveBeenCalled();
  await press(/Ran make/);
  expect(api.getStep).toHaveBeenCalledWith("c_1", 1);
  expect(page.text()).toContain("make all");
  expect(page.text()).toContain("built");
  await press(/Ran make/);
  expect(page.text()).not.toContain("built");
});

test("what a command prints is in sight while it runs, then folds unless it failed", async () => {
  const running = makeLine({ id: null, state: "now", what: "Running", time: "", since: Date.now() / 1000 - 5, open: true, printed: "line 1" });
  const page = await show(running);
  expect(page.text()).toContain("line 1");
  expect(page.text()).toContain("5 s");
  await page.change(makeLine());
  expect(page.text()).not.toContain("built");
  await page.change(makeLine({ state: "bad", open: true }));
  expect(page.text()).toContain("built");
});

test("what the user folded stays folded", async () => {
  const running = makeLine({ id: null, state: "now", open: true, printed: "line 1" });
  const page = await show(running);
  await press(/make/);
  await page.change({ ...running, printed: "line 1\nline 2" } as WorkRow);
  expect(page.text()).not.toContain("line 2");
  await page.change(makeLine({ state: "bad", open: true }));
  expect(page.text()).not.toContain("built");
});

test("a step without a detail does not open", async () => {
  await show(makeLine({ id: null }));
  expect(screen.getByRole<HTMLButtonElement>("button").disabled).toBe(true);
});

test("a diff, a picture and a detail that is gone are each shown their way", async () => {
  vi.mocked(api.getStep).mockResolvedValueOnce(detail({ form: "diff", text: "--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new" }));
  await show(makeLine());
  await press(/Ran make/);
  expect(document.querySelector(".diff__line--new")?.textContent).toBe("+new");
  expect(document.querySelectorAll(".diff__line")).toHaveLength(3);
  await press(/Ran make/);
  vi.mocked(api.getStep).mockResolvedValueOnce(detail({ text: "", picture: { mime: "image/png", data: "AAAA" } }));
  await press(/Ran make/);
  expect(document.querySelector("img")?.getAttribute("src")).toBe("data:image/png;base64,AAAA");
  await press(/Ran make/);
  vi.mocked(api.getStep).mockRejectedValueOnce(new Error("this step is gone"));
  await press(/Ran make/);
  expect(screen.getByText("this step is gone")).toBeTruthy();
});

test("the detail of a step is copied", async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  vi.stubGlobal("navigator", { clipboard: { writeText } });
  await show(makeLine());
  await press(/Ran make/);
  await press(/^Copy$/);
  expect(writeText).toHaveBeenCalledWith("built");
  expect(screen.getByRole("button", { name: "Copied" })).toBeTruthy();
  vi.unstubAllGlobals();
});
