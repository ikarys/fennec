import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/settings";
import type { McpSettings } from "../api/settings-types";
import { McpSection } from "./McpSection";

vi.mock("../api/settings");

const settings = (trouble = ""): McpSettings => ({
  servers: [
    {
      name: "box",
      place: "https://box/mcp",
      on: true,
      note: "1 of 2 tools on",
      trouble,
      tools: [
        { name: "look", about: "Looks inside.", acts: false, on: true },
        { name: "drop", about: "Drops it.", acts: true, on: false },
      ],
    },
  ],
  found: ["mem0"],
});

beforeEach(() => {
  vi.mocked(api.getMcp).mockResolvedValue(settings());
  vi.mocked(api.editMcp).mockReset().mockResolvedValue(settings());
});

test("a server and each of its tools are lent or not, and one that acts says so", async () => {
  render(<McpSection />);
  fireEvent.click(await screen.findByRole("checkbox", { name: "Lend the tools of box" }));
  expect(api.editMcp).toHaveBeenLastCalledWith({ do: "turn", name: "box", on: false });
  fireEvent.click(screen.getByLabelText("Lend drop"));
  expect(api.editMcp).toHaveBeenLastCalledWith({ do: "tick", name: "box", tool: "drop", on: true });
  expect(screen.getAllByText("can change things")).toHaveLength(1);
  fireEvent.click(screen.getByRole("button", { name: "Import from Claude Code" }));
  expect(api.editMcp).toHaveBeenLastCalledWith({ do: "import" });
  fireEvent.click(screen.getByRole("button", { name: "Remove box" }));
  expect(api.editMcp).toHaveBeenLastCalledWith({ do: "remove", name: "box" });
});

test("what is typed for a new server stays until it is accepted", async () => {
  vi.mocked(api.editMcp).mockRejectedValueOnce(new Error("Give it a short name"));
  render(<McpSection />);
  const at = await screen.findByLabelText<HTMLInputElement>("Address or command");
  fireEvent.change(screen.getByLabelText("Name"), { target: { value: "my box" } });
  fireEvent.change(at, { target: { value: "npx box" } });
  const form = screen.getByRole("form", { name: "Add a server" });
  fireEvent.submit(form);
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Asking it" }).disabled).toBe(true);
  expect((await screen.findByRole("alert")).textContent).toBe("Give it a short name");
  expect(at.value).toBe("npx box");
  fireEvent.submit(form);
  await vi.waitFor(() => expect(at.value).toBe(""));
  expect(api.editMcp).toHaveBeenLastCalledWith({ do: "add", name: "my box", at: "npx box", header: "" });
});

test("a server that does not answer says why in place of its tools", async () => {
  vi.mocked(api.getMcp).mockResolvedValue(settings("401 Unauthorized"));
  render(<McpSection />);
  expect(await screen.findByText("401 Unauthorized")).toBeTruthy();
  expect(screen.queryByText("1 of 2 tools on")).toBeNull();
});
