import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { Keep } from "../api/types";
import { Keeps } from "./Keeps";
import type { KeepFact } from "./Keeps";

const images: Keep = { place: "images", label: "images", text: "No oil painting", kept: false };
const show = (keeps: Keep[], taken = true) => {
  const onKeep = vi.fn<KeepFact>().mockResolvedValue(taken);
  render(<Keeps keeps={keeps} onKeep={onKeep} />);
  return onKeep;
};
const press = (name: string) => act(async () => fireEvent.click(screen.getByRole("button", { name })));
const type = (name: string, value: string) => fireEvent.change(screen.getByLabelText(name), { target: { value } });

test("a fact is kept, or not, in one press", async () => {
  const onKeep = show([images]);
  await press("Keep");
  expect(onKeep).toHaveBeenLastCalledWith("No oil painting", { place: "images", text: "No oil painting" });
  await press("Do not keep it");
  expect(onKeep).toHaveBeenLastCalledWith("No oil painting", null);
});

test("it is corrected first, and a refusal leaves what was typed", async () => {
  const onKeep = show([images], false);
  await press("Correct it first");
  type("Keep it for", "drawings");
  type("What to keep", "Never oil painting");
  await press("Keep");
  expect(onKeep).toHaveBeenCalledWith("No oil painting", { place: "drawings", text: "Never oil painting" });
  expect(screen.getByLabelText<HTMLInputElement>("What to keep").value).toBe("Never oil painting");
  fireEvent.keyDown(screen.getByLabelText("What to keep"), { key: "Escape" });
  expect(screen.getByRole("listitem").textContent).toContain("No oil painting for images");
});

test("what is kept has nothing left to press", () => {
  show([{ ...images, kept: true }]);
  expect(screen.getByText("Kept for images: No oil painting")).toBeTruthy();
  expect([screen.queryByRole("button"), screen.queryByText(/Remember this/)]).toEqual([null, null]);
});
