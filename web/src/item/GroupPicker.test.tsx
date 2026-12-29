import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { GroupPicker } from "./GroupPicker";

test("a session moves to a group, or to one made for it", async () => {
  const onPick = vi.fn<(group: string) => Promise<void>>(async () => undefined);
  const onNew = vi.fn<(name: string) => Promise<void>>(async () => undefined);
  render(<GroupPicker group="" groups={["UI"]} onPick={onPick} onNew={onNew} />);
  const list = screen.getByRole("combobox", { name: "Group" });
  fireEvent.change(list, { target: { value: "UI" } });
  expect(onPick).toHaveBeenCalledExactlyOnceWith("UI");
  fireEvent.change(list, { target: { value: "\n" } });
  const field = screen.getByRole("textbox", { name: "Group name" });
  fireEvent.change(field, { target: { value: "API" } });
  await act(async () => void fireEvent.keyDown(field, { key: "Enter" }));
  expect(onNew).toHaveBeenCalledExactlyOnceWith("API");
  expect(screen.getByRole("combobox")).toBeTruthy();
});
