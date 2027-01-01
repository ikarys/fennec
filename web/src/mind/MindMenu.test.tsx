import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { Brain, MindChange, Pick } from "../api/types";
import { MindMenu } from "./MindMenu";

const pick = (value: string, label: string, on = false): Pick => ({ value, label, on, off_limits: false });
const brain: Brain = {
  told: "Claude Code · Haiku",
  agents: [pick("", "Fennec"), pick("c/haiku", "Claude Code", true)],
  models: [pick("c/opus", "Opus"), pick("c/haiku", "Haiku", true)],
  efforts: [pick("", "usual", true), pick("high", "high")],
  note: "",
};

test("one button says what answers; its menu stays while the provider, the model and the effort are picked", async () => {
  const onChange = vi.fn<(change: MindChange) => Promise<unknown>>().mockResolvedValue(null);
  render(<MindMenu brain={brain} onChange={onChange} />);
  fireEvent.click(screen.getByRole("button", { name: "Answers with Claude Code · Haiku" }));
  const part = (name: string) => within(screen.getByRole("group", { name }));
  const press = (name: string, pick: string) => act(async () => void fireEvent.click(part(name).getByRole("button", { name: pick })));
  expect(part("Model").getByRole("button", { pressed: true }).textContent).toBe("Haiku");
  await press("Provider", "Fennec");
  await press("Model", "Opus");
  await press("Effort", "high");
  expect(screen.getByRole("dialog")).toBeTruthy();
  expect(onChange.mock.calls).toEqual([[{ model: "" }], [{ model: "c/opus" }], [{ effort: "high" }]]);
});

test("what there is no choice of is not shown", () => {
  render(<MindMenu brain={{ ...brain, agents: [], efforts: [] }} onChange={vi.fn()} />);
  fireEvent.click(screen.getByRole("button", { name: /Answers with/ }));
  expect(screen.getAllByRole("group")).toHaveLength(1);
});
