import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { leaveFor, spendLogin } from "../api/login";
import * as api from "../api/settings";
import type { McpServer, McpSettings } from "../api/settings-types";
import { McpSection } from "./McpSection";

vi.mock("../api/settings");
vi.mock("../api/login");

const nothing: McpServer["form"] = { at: "https://box/mcp", by: "nothing", kept: [], client: "", has_secret: false, scopes: "" };
const settings = (trouble = "", more: Partial<McpServer> = {}): McpSettings => ({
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
      login: "none",
      form: nothing,
      ...more,
    },
  ],
  found: ["mem0"],
});

const type = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
const sent = () => vi.mocked(api.editMcp).mock.lastCall?.[0];

beforeEach(() => {
  vi.mocked(spendLogin).mockReturnValue(null);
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
  expect(api.editMcp).toHaveBeenLastCalledWith({ do: "add", name: "my box", at: "npx box", way: { by: "nothing" } });
});

test("a server that does not answer says why in place of its tools", async () => {
  vi.mocked(api.getMcp).mockResolvedValue(settings("401 Unauthorized"));
  render(<McpSection />);
  expect(await screen.findByText("401 Unauthorized")).toBeTruthy();
  expect(screen.queryByText("1 of 2 tools on")).toBeNull();
});

test("a server is opened by a key, by headers or by a login", async () => {
  render(<McpSection />);
  await screen.findByRole("form", { name: "Add a server" });
  const add = async (by: string, fill: () => void) => {
    type("Name", "new");
    type("Address or command", "https://new/mcp");
    type("Opened with", by);
    fill();
    fireEvent.submit(screen.getByRole("form", { name: "Add a server" }));
    await vi.waitFor(() => expect(screen.getByLabelText<HTMLInputElement>("Name").value).toBe(""));
    return sent();
  };
  const at = { do: "add", name: "new", at: "https://new/mcp" };
  expect(await add("key", () => type("API key", "abc"))).toEqual({ ...at, way: { by: "key", key: "abc" } });
  const two = await add("headers", () => {
    type("Header", "X-Key");
    type("Value", "a");
    fireEvent.click(screen.getByRole("button", { name: "Header" }));
    const last = (label: string) => screen.getAllByLabelText(label)[1] as HTMLInputElement;
    fireEvent.change(last("Header"), { target: { value: "X-Team" } });
    fireEvent.change(last("Value"), { target: { value: "b" } });
  });
  expect(two).toEqual({
    ...at,
    way: {
      by: "headers",
      headers: [
        { name: "X-Key", value: "a" },
        { name: "X-Team", value: "b" },
      ],
    },
  });
  expect(await add("login", () => undefined)).toEqual({ ...at, way: { by: "login", client: "", secret: "", scopes: "" } });
});

test("a server is edited, and what is kept is named without its value", async () => {
  const form: McpServer["form"] = { ...nothing, by: "headers", kept: ["X-Key", "X-Team"] };
  vi.mocked(api.getMcp).mockResolvedValue(settings("", { form }));
  render(<McpSection />);
  fireEvent.click(await screen.findByRole("button", { name: "Edit box" }));
  const edit = within(screen.getByRole("form", { name: "Edit box" }));
  expect(edit.getAllByPlaceholderText("Kept. Type to replace it")).toHaveLength(2);
  fireEvent.click(edit.getAllByRole("button", { name: "Remove this header" })[1] as HTMLElement);
  fireEvent.click(edit.getByRole("button", { name: "Save" }));
  await vi.waitFor(() => expect(screen.queryByRole("form", { name: "Edit box" })).toBeNull());
  const headers = [{ name: "X-Key", value: "" }];
  expect(sent()).toEqual({ do: "change", name: "box", to: "box", at: "https://box/mcp", way: { by: "headers", headers } });
});

test("a login leaves for the page of the server, and is ended when the browser comes back", async () => {
  vi.mocked(api.getMcp).mockResolvedValue(settings("It asks you to log in", { login: "needed" }));
  vi.mocked(api.connectMcp).mockResolvedValue("https://box/authorize");
  const { unmount } = render(<McpSection />);
  fireEvent.click(await screen.findByRole("button", { name: "Connect" }));
  await vi.waitFor(() => expect(leaveFor).toHaveBeenCalledWith("https://box/authorize"));
  unmount();

  vi.mocked(spendLogin).mockReturnValue("http://localhost/?code=a&state=b");
  vi.mocked(api.finishMcp).mockResolvedValue(settings("", { login: "done" }));
  render(<McpSection />);
  expect(await screen.findByText("Connected")).toBeTruthy();
  expect(api.finishMcp).toHaveBeenCalledWith("http://localhost/?code=a&state=b");
  fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
  expect(sent()).toEqual({ do: "disconnect", name: "box" });
});
