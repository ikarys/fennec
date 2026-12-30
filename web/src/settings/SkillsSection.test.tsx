import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import * as api from "../api/settings";
import type { SkillGroup } from "../api/settings-types";
import { SkillsSection } from "./SkillsSection";

vi.mock("../api/settings");

const groups = (on: boolean): SkillGroup[] => [
  { project: "~/shop", label: "~/shop", note: "1 of 1 on", skills: [{ name: "adr", what: "Record a decision", path: ".claude/skills/adr/SKILL.md", on }] },
];

test("a skill is put out, and opens on what it says", async () => {
  vi.mocked(api.getSkills).mockResolvedValue(groups(true));
  vi.mocked(api.tellSkill).mockResolvedValue(groups(false));
  vi.mocked(api.readSkill).mockResolvedValue("# Steps");
  render(<SkillsSection />);
  const box = await screen.findByRole<HTMLInputElement>("checkbox", { name: "Tell the agent of adr" });
  fireEvent.click(box);
  expect(api.tellSkill).toHaveBeenCalledWith("adr", false);
  await vi.waitFor(() => expect(box.checked).toBe(false));
  const details = screen.getByText("adr").closest("details")!;
  details.open = true;
  fireEvent(details, new Event("toggle"));
  expect(await screen.findByRole("heading", { name: "Steps" })).toBeTruthy();
  expect(api.readSkill).toHaveBeenCalledWith("~/shop", "adr");
});

test("without any skill it says where they go", async () => {
  vi.mocked(api.getSkills).mockResolvedValue([]);
  render(<SkillsSection />);
  expect(await screen.findByText(/None yet/)).toBeTruthy();
});
