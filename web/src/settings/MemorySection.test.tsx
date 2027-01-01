import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/settings";
import type { MemoryView } from "../api/settings-types";
import { MemorySection } from "./MemorySection";

vi.mock("../api/settings");

const memory: MemoryView = {
  cost: "About 20 tokens at the start of every session.",
  sheets: [
    { name: "me", label: "you", note: "1 of 10", about: null, facts: [{ id: 1, text: "Short answers", at: 1, from: { id: "c_1", title: "Talk" } }] },
    { name: "images", label: "images", note: "1 of 20", about: "drawings", facts: [{ id: 2, text: "No oil painting", at: 1, from: null }] },
  ],
};
const onOpen = vi.fn<(id: string) => void>();
const show = () => act(async () => render(<MemorySection onOpen={onOpen} />));
const press = (name: string, at = 0) => act(async () => fireEvent.click(screen.getAllByRole("button", { name })[at]!));
const type = (field: HTMLElement, value: string) =>
  act(async () => {
    fireEvent.change(field, { target: { value } });
    fireEvent.blur(field);
  });

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(api.getMemory).mockResolvedValue(memory);
  vi.mocked(api.editMemory).mockResolvedValue(memory);
});

test("each fact is corrected, moved and forgotten where it is, and leads to its session", async () => {
  await show();
  await type(screen.getAllByLabelText("Fact")[0]!, "Short answers, in French");
  expect(api.editMemory).toHaveBeenLastCalledWith({ do: "amend", id: 1, text: "Short answers, in French" });
  await press("Talk");
  expect(onOpen).toHaveBeenCalledWith("c_1");
  await press("Move it", 1);
  await type(screen.getByLabelText("Move it to"), "me");
  expect(api.editMemory).toHaveBeenLastCalledWith({ do: "move", id: 2, place: "me" });
  expect(screen.queryByLabelText("Move it to")).toBeNull();
  await press("Forget it", 1);
  expect(api.editMemory).toHaveBeenLastCalledWith({ do: "forget", id: 2 });
  await type(screen.getByLabelText("What images covers"), "drawings, with Klein");
  expect(api.editMemory).toHaveBeenLastCalledWith({ do: "describe", name: "images", about: "drawings, with Klein" });
});

test("a whole sheet goes once the user has said so", async () => {
  await show();
  await press("Forget all about images");
  expect(api.editMemory).not.toHaveBeenCalled();
  await press("Forget");
  expect(api.editMemory).toHaveBeenCalledWith({ do: "forget_sheet", name: "images" });
});

test("a fact is added, and a refusal leaves what was typed", async () => {
  vi.mocked(api.getMemory).mockResolvedValue({ cost: "", sheets: [] });
  await show();
  expect(screen.getByText(/Nothing is kept yet/)).toBeTruthy();
  const fact = screen.getByLabelText<HTMLInputElement>("The fact");
  fireEvent.change(screen.getByLabelText("What it is about"), { target: { value: "images" } });
  fireEvent.change(fact, { target: { value: "No oil painting" } });
  vi.mocked(api.editMemory).mockRejectedValueOnce(new Error("It is kept already"));
  await press("Keep it");
  expect([screen.getByRole("alert").textContent, fact.value]).toEqual(["It is kept already", "No oil painting"]);
  await press("Keep it");
  expect(api.editMemory).toHaveBeenLastCalledWith({ do: "add", place: "images", text: "No oil painting" });
  expect([screen.getAllByRole("heading", { level: 2 }).length, fact.value]).toEqual([2, ""]);
});
