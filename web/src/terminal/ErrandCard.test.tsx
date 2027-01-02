import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { Errand, Word } from "../api/step-types";
import { ErrandCard } from "./ErrandCard";

const errand: Errand = {
  number: 1, command: "ls", why: "", by_hand: false, repeats: true, programs: true, all: true, fences: true, server: "",
};
const press = (name: string) => act(async () => fireEvent.click(screen.getByRole("button", { name })));

test("a dropdown with short scopes, instead of checkboxes", async () => {
  const onWord = vi.fn<(word: Word) => Promise<unknown>>().mockResolvedValue(undefined);
  render(<ErrandCard errand={errand} onWord={onWord} />);
  expect(screen.queryAllByRole("checkbox")).toHaveLength(0);
  const scope = screen.getByRole("combobox", { name: "Don't ask again for" }) as HTMLSelectElement;
  expect(scope.value).toBe("");
  expect([...scope.options].map((option) => option.text)).toEqual([
    "Once only", "This exact command", "This command, any arguments", "Session, except risky", "All commands",
  ]);
  fireEvent.change(scope, { target: { value: "programs" } });
  await press("Run");
  expect(onWord).toHaveBeenCalledWith("programs");
});

test("once only runs without a scope, and only offered scopes are listed", async () => {
  const onWord = vi.fn<(word: Word) => Promise<unknown>>().mockResolvedValue(undefined);
  const { unmount } = render(<ErrandCard errand={{ ...errand, repeats: false, programs: false, fences: false }} onWord={onWord} />);
  const scope = screen.getByRole("combobox", { name: "Don't ask again for" }) as HTMLSelectElement;
  expect([...scope.options].map((option) => option.text)).toEqual(["Once only", "All commands"]);
  await press("Run");
  expect(onWord).toHaveBeenCalledWith("run");
  unmount();
  render(<ErrandCard errand={{ ...errand, repeats: false, programs: false, fences: false, all: false }} onWord={onWord} />);
  expect(screen.queryByRole("combobox")).toBeNull();
});

test("choosing the fenced scope shows what runs without asking", () => {
  render(<ErrandCard errand={errand} onWord={async () => undefined} />);
  fireEvent.change(screen.getByRole("combobox", { name: "Don't ask again for" }), { target: { value: "fence" } });
  expect(screen.getByText(/Without asking: reading your files/)).toBeTruthy();
});
