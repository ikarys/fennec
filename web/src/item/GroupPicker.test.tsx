import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { GroupPicker } from "./GroupPicker";

test("a session moves to a group, under another session, or to a group made for it", async () => {
  const onPick = vi.fn<(group: string) => Promise<void>>(async () => undefined);
  const onNew = vi.fn<(name: string) => Promise<void>>(async () => undefined);
  const onUnder = vi.fn<(id: string) => Promise<void>>(async () => undefined);
  const heads = [{ id: "c_1", title: "The shop" }];
  const does = { onPick, onUnder, onNew };
  const { rerender } = render(<GroupPicker group="" groups={["UI"]} above="" heads={heads} {...does} />);
  const list = screen.getByRole("combobox", { name: "Group" });
  fireEvent.change(list, { target: { value: "UI" } });
  expect(onPick).toHaveBeenCalledExactlyOnceWith("UI");
  fireEvent.change(list, { target: { value: "\nc_1" } });
  expect(onUnder).toHaveBeenCalledExactlyOnceWith("c_1");
  rerender(<GroupPicker group="UI" groups={["UI"]} above="c_1" heads={heads} {...does} />);
  expect((list as HTMLSelectElement).selectedOptions[0]?.textContent).toBe("Under The shop");
  fireEvent.change(list, { target: { value: "\n" } });
  const field = screen.getByRole("textbox", { name: "Group name" });
  fireEvent.change(field, { target: { value: "API" } });
  await act(async () => void fireEvent.keyDown(field, { key: "Enter" }));
  expect(onNew).toHaveBeenCalledExactlyOnceWith("API");
  expect(screen.getByRole("combobox")).toBeTruthy();
});
