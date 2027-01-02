import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/settings";
import type { ModelServer, ModelSettings, ServedModel } from "../api/settings-types";
import { ModelsSection } from "./ModelsSection";

vi.mock("../api/settings");

const model = (id: string, over: Partial<ServedModel> = {}): ServedModel => ({
  id,
  label: id,
  standing: "",
  offered: true,
  added: false,
  named: "",
  tokens: null,
  holds: null,
  ...over,
});

const server = (url: string, over: Partial<ModelServer> = {}): ModelServer => ({
  url,
  name: "",
  standing: "1 model",
  trouble: false,
  by: "nothing",
  kept: [],
  fixed: "",
  models: [],
  ...over,
});

const settings = (over: Partial<ModelSettings> = {}): ModelSettings => ({
  start: { told: "", agents: [], models: [], efforts: [], note: "" },
  apart: false,
  refine: { told: "", agents: [], models: [], efforts: [], note: "" },
  agents: [],
  servers: [server("http://a/v1", { models: [model("glimmer", { label: "Glimmer", holds: 4096 })] }), server("http://b/v1", { name: "Box", by: "key" })],
  public: [{ value: "https://router/v1", label: "Router", on: false, off_limits: false }],
  pictures: [{ value: "", label: "The one its server names", on: true, off_limits: false }],
  context: null,
  usual_context: "Told by the server",
  ...over,
});

const type = (field: HTMLElement, value: string): void => {
  fireEvent.change(field, { target: { value } });
  fireEvent.blur(field);
};
const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
const sent = () => vi.mocked(api.editModels).mock.lastCall?.[0];

const changed = vi.fn<() => void>();
const show = async (over?: Partial<ModelSettings>): Promise<void> => {
  vi.mocked(api.getModels).mockResolvedValue(settings(over));
  render(<ModelsSection onChange={changed} />);
  await screen.findByRole("heading", { name: /Providers/ });
};

beforeEach(() => {
  vi.mocked(api.editModels).mockResolvedValue(settings());
});

test("a provider is added with its key and removed, and the page hears of it", async () => {
  await show();
  const form = within(screen.getByRole("form", { name: "Add a provider" }));
  expect(form.getAllByRole("option", { hidden: true }).map((one) => one.textContent)).toEqual(["Router", "No key", "API key", "Headers"]);
  fireEvent.change(form.getByLabelText("Address"), { target: { value: "router" } });
  fireEvent.change(form.getByLabelText("Opened with"), { target: { value: "key" } });
  fireEvent.change(form.getByLabelText("API key"), { target: { value: "hush" } });
  fireEvent.submit(screen.getByRole("form", { name: "Add a provider" }));
  expect(sent()).toEqual({ do: "add", name: "", at: "router", way: { by: "key", key: "hush" } });
  await vi.waitFor(() => expect(changed).toHaveBeenCalled());
  press("Remove Box");
  expect(sent()).toEqual({ do: "remove", url: "http://b/v1" });
  press("Ask Box again for its models");
  expect(sent()).toEqual({ do: "look", url: "http://b/v1" });
});

test("a provider is set again without its key", async () => {
  await show();
  press("Edit Box");
  const form = screen.getByRole("form", { name: "Edit Box" });
  expect(within(form).getByLabelText<HTMLInputElement>("API key").placeholder).toMatch(/^Kept/);
  fireEvent.change(within(form).getByLabelText("Name"), { target: { value: "Bigger box" } });
  fireEvent.submit(form);
  expect(sent()).toEqual({ do: "change", url: "http://b/v1", name: "Bigger box", at: "http://b/v1", way: { by: "key", key: "" } });
  await screen.findByRole("button", { name: "Edit Box" });
});

test("a provider is opened by a header in the place of the key", async () => {
  await show({ servers: [server("http://b/v1", { name: "Box", by: "headers", kept: ["x-litellm-api-key"] })] });
  expect(screen.getByText("Headers kept")).toBeTruthy();
  press("Edit Box");
  const form = screen.getByRole("form", { name: "Edit Box" });
  expect(within(form).getByLabelText<HTMLInputElement>("Header").value).toBe("x-litellm-api-key");
  fireEvent.change(within(form).getByLabelText("Value"), { target: { value: "hush" } });
  fireEvent.submit(form);
  const way = { by: "headers", headers: [{ name: "x-litellm-api-key", value: "hush" }] };
  expect(sent()).toEqual({ do: "change", url: "http://b/v1", name: "Box", at: "http://b/v1", way });
  await screen.findByRole("button", { name: "Edit Box" });
});

test("what the environment decides is said and cannot be touched", async () => {
  await show({ servers: [server("http://a/v1", { fixed: "Set by FENNEC_MODEL_URL" })] });
  expect(screen.getByText("Set by FENNEC_MODEL_URL")).toBeTruthy();
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Remove http://a/v1" }).disabled).toBe(true);
  press("Edit http://a/v1");
  const form = within(screen.getByRole("form", { name: "Edit http://a/v1" }));
  expect(form.getByLabelText<HTMLInputElement>("Address").readOnly).toBe(true);
});

test("a model is named, told what it holds, added by hand and removed", async () => {
  await show({ servers: [server("http://a/v1", { models: [model("big", { tokens: 9 }), model("mine", { added: true })] })] });
  const big = { do: "set_model", url: "http://a/v1", id: "big" };
  type(screen.getByLabelText("Name of big"), "Large");
  expect(sent()).toEqual({ ...big, label: "Large", tokens: 9 });
  type(screen.getByLabelText("Tokens big holds"), "");
  expect(sent()).toEqual({ ...big, label: "", tokens: null });
  type(screen.getByLabelText("Add a model by hand"), "small");
  expect(sent()).toEqual({ do: "add_model", url: "http://a/v1", id: "small", label: "", tokens: null });
  expect(screen.queryByRole("button", { name: "Remove big" })).toBeNull();
  press("Remove mine");
  expect(sent()).toEqual({ do: "drop_model", url: "http://a/v1", id: "mine" });
  await vi.waitFor(() => expect(changed).toHaveBeenCalled());
});

test("of hundreds of models, the ones in the menus are shown, and the ones looked for", async () => {
  const many = Array.from({ length: 200 }, (_, at) => model(`lab/one-${at}`, { offered: at === 7 }));
  await show({ servers: [server("http://a/v1", { models: many })] });
  const shown = () => screen.getAllByRole("checkbox", { name: /^Offer/ }).length;
  expect(shown()).toBe(1);
  const find = screen.getByRole("searchbox", { name: "Find a model" });
  fireEvent.change(find, { target: { value: "ONE-19" } });
  expect(shown()).toBe(11);
  fireEvent.change(find, { target: { value: "lab" } });
  expect(shown()).toBe(50);
  expect(screen.getByText(/^150 more/)).toBeTruthy();
});

test("a model leaves the menus, and a refusal is said", async () => {
  await show();
  vi.mocked(api.editModels).mockRejectedValue(new Error("One model must stay offered"));
  fireEvent.click(screen.getByRole("checkbox", { name: "Offer Glimmer in the menus" }));
  expect(api.editModels).toHaveBeenLastCalledWith({ do: "offer", url: "http://a/v1", id: "glimmer", on: false });
  expect((await screen.findByRole("alert")).textContent).toBe("One model must stay offered");
});

test("a number of tokens is sent, and an empty one counts on the server", async () => {
  await show({ context: 9 });
  const field = screen.getByRole("textbox", { name: "Tokens a model holds" });
  for (const [typed, tokens] of [["32768", 32768], ["", null], ["many", 0]] as const) {
    fireEvent.change(field, { target: { value: typed } });
    fireEvent.blur(field);
    await vi.waitFor(() => expect(api.editModels).toHaveBeenLastCalledWith({ do: "context", tokens }));
    vi.mocked(api.editModels).mockResolvedValue(settings({ context: 9 }));
  }
});
