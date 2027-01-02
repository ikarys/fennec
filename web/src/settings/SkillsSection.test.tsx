import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import * as api from "../api/settings";
import type { SkillsView } from "../api/settings-types";
import { SkillsSection } from "./SkillsSection";

vi.mock("../api/settings");

const places = [
  { project: "", label: "All your projects" },
  { project: "~/shop", label: "~/shop" },
];
const skill = (name: string, on: boolean, except = "") => ({ name, what: `Does ${name}`, path: `~/.claude/skills/${name}/SKILL.md`, on, except });
const view = (on: boolean, project = ""): SkillsView => ({
  places,
  group: { project, note: "2 of 2 on", skills: [skill("adr", on), skill("unity", on, "on in ~/shop")] },
});

test("a skill is put out, and opens on what it says", async () => {
  vi.mocked(api.getSkills).mockResolvedValue(view(true));
  vi.mocked(api.tellSkills).mockResolvedValue(view(false));
  vi.mocked(api.readSkill).mockResolvedValue("# Steps");
  render(<SkillsSection />);
  const box = await screen.findByRole<HTMLInputElement>("checkbox", { name: "Tell the agent of adr" });
  fireEvent.click(box);
  expect(api.tellSkills).toHaveBeenCalledWith("", ["adr"], false);
  await vi.waitFor(() => expect(box.checked).toBe(false));
  expect(screen.getByText("on in ~/shop")).toBeTruthy();
  const details = screen.getByText("adr").closest("details")!;
  details.open = true;
  fireEvent(details, new Event("toggle"));
  expect(await screen.findByRole("heading", { name: "Steps" })).toBeTruthy();
  expect(api.readSkill).toHaveBeenCalledWith("", "adr");
});

test("the ones that are found are put out at once, in one project", async () => {
  vi.mocked(api.getSkills).mockImplementation(async (project) => view(true, project));
  vi.mocked(api.tellSkills).mockResolvedValue(view(false, "~/shop"));
  render(<SkillsSection />);
  const where = await screen.findByRole("combobox", { name: "Where" });
  await act(async () => fireEvent.change(where, { target: { value: "~/shop" } }));
  expect(api.getSkills).toHaveBeenLastCalledWith("~/shop");
  fireEvent.change(screen.getByRole("searchbox", { name: "Find a skill" }), { target: { value: "UNI" } });
  expect(screen.getAllByRole("checkbox")).toHaveLength(1);
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "All off" })));
  expect(api.tellSkills).toHaveBeenCalledWith("~/shop", ["unity"], false);
});

test("without any skill it says where they go", async () => {
  vi.mocked(api.getSkills).mockResolvedValue({ places, group: { project: "", note: "", skills: [] } });
  render(<SkillsSection />);
  expect(await screen.findByText(/None yet/)).toBeTruthy();
});
