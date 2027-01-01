import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as client from "../api/client";
import * as api from "../api/settings";
import type { ModelAgent, ModelSettings } from "../api/settings-types";
import { brain } from "../testing-items";
import { AgentsSection } from "./AgentsSection";

const { showTerminal } = vi.hoisted(() => ({
  showTerminal: vi.fn<(box: HTMLElement, address: string, onEnd: () => void) => object>(() => ({ focus: () => undefined, leave: () => undefined })),
}));

vi.mock("../api/settings");
vi.mock("../terminal/screen", () => ({ showTerminal }));

const model = { id: "claude-code/opus", label: "Opus", standing: "", offered: true, added: false, named: "", tokens: null, holds: null };
const agent = (over: Partial<ModelAgent> = {}): ModelAgent => ({ id: "claude-code", name: "Claude Code", standing: "Ready", login: "out", models: [], ...over });
const settings = (agents: ModelAgent[]): ModelSettings => ({
  start: {
    ...brain,
    agents: [
      { value: "", label: "Fennec", on: true, off_limits: false },
      { value: model.id, label: "Claude Code", on: false, off_limits: false },
    ],
  },
  apart: false,
  refine: {
    ...brain,
    agents: [],
    models: [
      { value: "", label: "The one of new sessions", on: true, off_limits: false },
      { value: "small", label: "Small", on: false, off_limits: false },
    ],
    efforts: [],
    note: "",
  },
  agents,
  servers: [],
  public: [],
  pictures: [],
  context: null,
  usual_context: "",
});

const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
const sent = () => vi.mocked(api.editModels).mock.lastCall?.[0];

const changed = vi.fn<() => void>();
const show = async (over?: Partial<ModelAgent>): Promise<void> => {
  const all = settings([agent(over)]);
  vi.mocked(api.getModels).mockResolvedValue(all);
  vi.mocked(api.editModels).mockResolvedValue(all);
  render(<AgentsSection onChange={changed} />);
  await screen.findByRole("heading", { name: /With your own plan/ });
};

beforeEach(() => {
  changed.mockClear();
});

test("new sessions start with the agent that is picked, unless they follow the last one", async () => {
  const think = vi.spyOn(client, "think").mockResolvedValue(brain);
  await show();
  fireEvent.change(screen.getByRole("combobox", { name: "Provider" }), { target: { value: model.id } });
  expect(think).toHaveBeenCalledWith({ model: model.id });
  await vi.waitFor(() => expect(changed).toHaveBeenCalled());
  fireEvent.click(screen.getByRole("checkbox", { name: /^Follow/ }));
  expect(sent()).toEqual({ do: "apart", apart: true });
});

test("a task can be refined by another model than the one of new sessions", async () => {
  await show();
  const menu = screen.getByRole("option", { name: "The one of new sessions" }).closest("select") as HTMLSelectElement;
  fireEvent.change(menu, { target: { value: "small" } });
  expect(sent()).toEqual({ do: "refine", model: "small" });
  await vi.waitFor(() => expect(changed).toHaveBeenCalled());
});

test("the user logs in to an agent in a terminal, and it is looked at once that is over", async () => {
  await show({ standing: "Not logged in", login: "in" });
  expect(screen.getByText("Not logged in")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Log out of Claude Code" })).toBeNull();
  press("Log in");
  await vi.waitFor(() => expect(showTerminal).toHaveBeenCalled());
  expect(showTerminal.mock.lastCall?.[1]).toContain("/api/settings/agents/claude-code/in/terminal");
  act(() => showTerminal.mock.lastCall?.[2]());
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(sent()).toEqual({ do: "look", url: "claude-code" });
  await vi.waitFor(() => expect(changed).toHaveBeenCalled());
});

test("the models of an agent leave the menus, and the user logs out of it", async () => {
  await show({ models: [model] });
  expect(screen.queryByRole("button", { name: "Log in" })).toBeNull();
  fireEvent.click(screen.getByRole("checkbox", { name: "Offer Opus in the menus" }));
  expect(sent()).toEqual({ do: "offer", url: "claude-code", id: "claude-code/opus", on: false });
  await vi.waitFor(() => expect(changed).toHaveBeenCalled());
  press("Log out of Claude Code");
  await vi.waitFor(() => expect(showTerminal.mock.lastCall?.[1]).toContain("/claude-code/out/terminal"));
});
