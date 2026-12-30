import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { getContext } from "../api/client";
import type { ContextRow, Gauge, Makeup } from "../api/types";
import { ContextLine } from "./ContextLine";

vi.mock("../api/client");

const gauge: Gauge = { held: "79%", level: { used: 79, tight: 80, is_tight: false }, sums_up: false, cost: "11.0M in · 52k out" };
const row = (name: string, more: Partial<ContextRow> = {}): ContextRow => ({ name, count: "", size: "9.4k", share: "4%", width: 10, free: false, rows: [], ...more });
const makeup: Makeup = {
  held: "159k",
  of: "of 200k tokens",
  rows: [row("What its tools gave back", { count: "124 results", rows: [row("shell")] }), row("Free", { free: true })],
  blocked: "",
  foot: "Sizes by part are estimates.",
};
const onCompact = vi.fn<() => Promise<unknown>>().mockResolvedValue(undefined);
const line = (more: Partial<Gauge> = {}, works = false) => <ContextLine id="c_0a" gauge={{ ...gauge, ...more }} works={works} onCompact={onCompact} />;
const press = (name: RegExp) => act(async () => fireEvent.click(screen.getByRole("button", { name })));
const panel = () => screen.queryByRole("region", { name: "Context" });

beforeEach(() => {
  vi.mocked(getContext).mockReset().mockResolvedValue(makeup);
});

test("the line says how full the model is, in words too when it is tight", () => {
  const { container, rerender } = render(line());
  expect(container.textContent).toBe("Context 79%11.0M in · 52k out");
  rerender(line({ level: { used: 82, tight: 80, is_tight: true } }));
  expect(container.textContent).toContain("It sums up before its next answer");
  rerender(line({ sums_up: true }));
  expect(screen.getByRole("status").textContent).toBe("Summing up the conversation…");
  rerender(line({ held: "12k", level: null }));
  expect(container.textContent).toContain("12k tokens of context");
});

test("a click shows what fills it, a part unfolds, and it is summed up from there", async () => {
  render(line());
  expect(getContext).not.toHaveBeenCalled();
  await press(/Context/);
  expect(panel()?.textContent).toContain("159k of 200k tokens");
  expect(screen.queryByText("shell")).toBeNull();
  await press(/What its tools gave back/);
  expect(screen.getByText("shell")).toBeTruthy();
  await press(/Compact/);
  expect(onCompact).toHaveBeenCalledOnce();
});

test("the detail is read again when the line or the agent changes", async () => {
  const { rerender } = render(line());
  await press(/Context/);
  vi.mocked(getContext).mockResolvedValue({ ...makeup, blocked: "Compact waits for the end of its answer" });
  await act(async () => rerender(line({}, true)));
  expect(getContext).toHaveBeenCalledTimes(2);
  const button = screen.getByRole<HTMLButtonElement>("button", { name: /Compact/ });
  expect([button.disabled, button.title]).toEqual([true, "Compact waits for the end of its answer"]);
});

test("Escape and a click elsewhere close it", async () => {
  render(line());
  await press(/Context/);
  fireEvent.keyDown(screen.getByRole("button", { name: /Compact/ }), { key: "Escape" });
  expect([panel(), document.activeElement?.className]).toEqual([null, "context__line"]);
  await press(/Context/);
  fireEvent.pointerDown(document.body);
  expect(panel()).toBeNull();
});

test("what went wrong is said in the panel", async () => {
  vi.mocked(getContext).mockRejectedValue(new Error("No such session"));
  render(line());
  await press(/Context/);
  expect(screen.getByRole("alert").textContent).toBe("No such session");
});
