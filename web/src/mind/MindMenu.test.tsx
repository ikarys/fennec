import { act, fireEvent, render, screen } from "@testing-library/react";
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

test("one button says what answers; an agent and an effort keep it open, a model closes it", async () => {
  const onChange = vi.fn<(change: MindChange) => Promise<unknown>>().mockResolvedValue(null);
  render(<MindMenu brain={brain} onChange={onChange} />);
  fireEvent.click(screen.getByRole("button", { name: "Answers with Claude Code · Haiku" }));
  const press = (name: string) => act(async () => void fireEvent.click(screen.getByRole("button", { name })));
  expect(screen.getByRole("button", { current: true }).textContent).toBe("Haiku");
  await press("Fennec");
  await press("high");
  expect(screen.getByRole("dialog")).toBeTruthy();
  await press("Opus");
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(onChange.mock.calls).toEqual([[{ model: "" }], [{ effort: "high" }], [{ model: "c/opus" }]]);
});
