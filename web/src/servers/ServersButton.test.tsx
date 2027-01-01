import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/client";
import type { Server } from "../api/types";
import { ServersButton } from "./ServersButton";

vi.mock("../api/client");

const off: Server = { id: 1, name: "site", command: "npm run dev", inside: "web", port: null, press: "start", note: "", tone: "calm", address: "", round: 0 };
const on: Server = { ...off, id: 2, name: "api", press: "stop", note: "Running", tone: "running", address: "http://localhost:5173/", round: 3 };
const found = { name: "compose", command: "docker compose up", inside: "", port: null };

const show = async (list: Server[]) => {
  const [onOrder, onOutput] = [vi.fn<(order: object) => Promise<unknown>>().mockResolvedValue(true), vi.fn<(server: number) => void>()];
  render(<ServersButton id="c_1" servers={{ list, tone: "calm" }} onOrder={onOrder} onOutput={onOutput} />);
  await press("Servers");
  return { onOrder, onOutput };
};
const press = (name: string, line?: string) =>
  act(async () => fireEvent.click((line === undefined ? screen : within(screen.getByRole("group", { name: line }))).getByRole("button", { name })));

beforeEach(() => {
  vi.mocked(api.getOffers).mockResolvedValue([found]);
});

test("a server is started, stopped and reached from its line", async () => {
  const page = await show([off, on]);
  expect(screen.getByRole("group", { name: "site" }).textContent).toContain("npm run dev");
  const link = screen.getByRole("link", { name: "localhost:5173" });
  expect([link.getAttribute("href"), link.getAttribute("rel")]).toEqual([on.address, "noopener noreferrer"]);
  await press("Start", "site");
  await press("Restart", "api");
  await press("Stop", "api");
  expect(page.onOrder.mock.calls.map(([order]) => order)).toEqual([{ do: "start", id: 1 }, { do: "start", id: 2 }, { do: "stop", id: 2 }]);
  expect(within(screen.getByRole("group", { name: "site" })).queryByRole("button", { name: "Output" })).toBeNull();
  await press("Output", "api");
  expect(page.onOutput).toHaveBeenCalledWith(2);
});

test("what the files can start shows its command, and starts with one press", async () => {
  const page = await show([]);
  expect(screen.getByRole("group", { name: "compose" }).textContent).toContain("docker compose up");
  await press("Add and start", "compose");
  expect(page.onOrder).toHaveBeenCalledWith({ do: "write", ...found, start: true });
});

test("a server is written, and a refusal is said where it is typed", async () => {
  await show([off]);
  await press("Change", "site");
  const box = (name: string) => screen.getByLabelText<HTMLInputElement>(name);
  expect([box("Name").value, box("Folder").value, box("Port").value]).toEqual(["site", "web", ""]);
  fireEvent.change(box("Port"), { target: { value: "3000" } });
  vi.mocked(api.act).mockRejectedValueOnce(new Error("no such folder"));
  await press("Save");
  expect(screen.getByRole("alert").textContent).toBe("no such folder");
  await press("Save and start");
  expect(api.act).toHaveBeenLastCalledWith("c_1", "servers", { do: "write", id: 1, name: "site", command: "npm run dev", inside: "web", port: 3000, start: true });
  expect(screen.queryByRole("dialog", { name: "site" })).toBeNull();
});
