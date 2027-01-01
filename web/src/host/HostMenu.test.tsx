import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import * as api from "../api/client";
import type { Host } from "../api/types";
import { build } from "../testing-items";
import { HostMenu } from "./HostMenu";

vi.mock("../api/client");

const plan: Host = { ...build, id: "plan", name: "Plan", about: "thinks it through", on: false };
const vera: Host = { ...plan, id: "a1", name: "Vera", about: "Reviewer, with Qwen4", model: "Qwen4" };

const open = async () => {
  vi.mocked(api.getHosts).mockResolvedValue({ ready: [build, plan], team: [vera] });
  const onPick = vi.fn<(host: Host) => unknown>();
  render(<HostMenu host={build} onPick={onPick} />);
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "You talk to Build" })));
  return onPick;
};
const press = (name: RegExp) => act(async () => void fireEvent.click(screen.getByRole("button", { name })));

test("the others are offered with what they do, and picking one closes the menu", async () => {
  const onPick = await open();
  expect(api.getHosts).toHaveBeenCalledWith("");
  expect(screen.getByRole("button", { current: true }).textContent).toContain("Build");
  await press(/Vera.*Reviewer, with Qwen4/);
  expect(onPick).toHaveBeenCalledWith(vera);
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a new agent is hired, then written on its page; a refusal is said there", async () => {
  await open();
  vi.mocked(api.manage).mockRejectedValueOnce(new Error("The team is full"));
  await press(/New agent/);
  expect(screen.getByRole("alert").textContent).toBe("The team is full");
  vi.mocked(api.manage).mockResolvedValueOnce("a2");
  await press(/New agent/);
  expect(api.manage).toHaveBeenLastCalledWith("agents");
  expect(window.location.hash).toContain("agent/a2");
});
