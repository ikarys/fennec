import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { getDiff } from "../api/client";
import type { Pick } from "../api/types";
import { Diff } from "./Diff";

vi.mock("../api/client", () => ({ getDiff: vi.fn() }));

const pick = (value: string, on: boolean): Pick => ({ value, label: value, on, off_limits: false });

test("the changes come from the moment the user picks", async () => {
  vi.mocked(getDiff).mockImplementation(async (_id, _path, since) => ({
    diff: since === "start" ? "+all" : "+new",
    since: [pick("start", since === "start"), pick("reading", since !== "start")],
  }));
  await act(async () => render(<Diff id="c_0a" path="a.py" version={1} />));
  expect(screen.getByText("+new")).toBeTruthy();
  await act(async () => fireEvent.change(screen.getByRole("combobox"), { target: { value: "start" } }));
  expect(getDiff).toHaveBeenLastCalledWith("c_0a", "a.py", "start");
  expect(screen.getByText("+all")).toBeTruthy();
});

test("nothing is offered when there is no choice, and an error is told", async () => {
  vi.mocked(getDiff).mockRejectedValue(new Error("This file is no longer waiting"));
  await act(async () => render(<Diff id="c_0a" path="a.py" version={1} />));
  expect(screen.queryByRole("combobox")).toBeNull();
  expect(screen.getByText("This file is no longer waiting")).toBeTruthy();
});
