import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/settings";
import type { ModelSettings } from "../api/settings-types";
import { ModelsSection } from "./ModelsSection";

vi.mock("../api/settings");

const settings = (over: Partial<ModelSettings> = {}): ModelSettings => ({
  start: { models: [{ value: "glimmer", label: "Glimmer", on: true, off_limits: false }], efforts: [], note: "" },
  apart: false,
  servers: [
    { url: "http://a/v1", standing: "2 models", up: true },
    { url: "http://b/v1", standing: "Does not answer", up: false },
  ],
  models: [
    { id: "glimmer", label: "Glimmer", standing: "Loaded", offered: true },
  ],
  pictures: [{ value: "", label: "The one its server names", on: true, off_limits: false }],
  context: null,
  fixed: { servers: "", pictures: "", context: "" },
  ...over,
});

const changed = vi.fn<() => void>();
const show = async (over?: Partial<ModelSettings>): Promise<void> => {
  vi.mocked(api.getModels).mockResolvedValue(settings(over));
  render(<ModelsSection onChange={changed} />);
  await screen.findByText("http://a/v1");
};

beforeEach(() => {
  vi.mocked(api.editModels).mockResolvedValue(settings());
});

test("a server is added and removed, and the page hears of it", async () => {
  await show();
  const field = screen.getByRole("textbox", { name: "Add a server" });
  fireEvent.change(field, { target: { value: "box:1" } });
  fireEvent.blur(field);
  expect(api.editModels).toHaveBeenLastCalledWith({ do: "add", url: "box:1" });
  await vi.waitFor(() => expect(changed).toHaveBeenCalled());
  fireEvent.click(screen.getByRole("button", { name: "Remove http://b/v1" }));
  expect(api.editModels).toHaveBeenLastCalledWith({ do: "remove", url: "http://b/v1" });
});

test("what the environment decides is said and cannot be touched", async () => {
  await show({ fixed: { servers: "Set by FENNEC_MODEL_URL", pictures: "Set by FENNEC_IMAGE_MODEL", context: "" } });
  expect(screen.getByText("Set by FENNEC_MODEL_URL")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /Remove/ })).toBeNull();
  expect(screen.queryByRole("textbox", { name: "Add a server" })).toBeNull();
  expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "Model of the pictures" }).disabled).toBe(true);
});

test("a model leaves the menus, and a refusal is said", async () => {
  await show();
  vi.mocked(api.editModels).mockRejectedValue(new Error("One model must stay offered"));
  fireEvent.click(screen.getByRole("checkbox", { name: "Glimmer" }));
  expect(api.editModels).toHaveBeenLastCalledWith({ do: "offer", id: "glimmer", on: false });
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
