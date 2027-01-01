import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api/client";
import { makeFactory } from "../testing-items";
import { QuickNote } from "./QuickNote";

vi.mock("../api/client");

const here = { folder: "/home/me/blog", label: "blog" };
const onClose = vi.fn<() => void>();
beforeEach(() => {
  onClose.mockClear();
  vi.mocked(api.getFactory).mockResolvedValue(makeFactory());
  vi.mocked(api.manage).mockReset().mockResolvedValue("t1");
  vi.mocked(api.splitTasks).mockReset().mockResolvedValue({ act: "", titles: [], left: "" });
});
const start = async () => {
  const view = render(<QuickNote shown here={here} onClose={onClose} />);
  await act(async () => undefined);
  return (shown: boolean) => act(async () => view.rerender(<QuickNote shown={shown} here={here} onClose={onClose} />));
};
const line = () => screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Note" });
const type = (value: string) => act(async () => void fireEvent.change(line(), { target: { value } }));
const enter = () => act(async () => void fireEvent.keyDown(line(), { key: "Enter" }));

test("Enter keeps the note in the project where the user is", async () => {
  await start();
  await enter();
  expect(api.manage, "nothing is written").not.toHaveBeenCalled();
  await type("Fix the cart");
  await enter();
  expect(api.manage).toHaveBeenCalledWith("tasks", { project: "/home/me/blog", text: "Fix the cart" });
  expect(onClose).toHaveBeenCalledOnce();
  expect(line().value).toBe("");
});

test("another project can be picked, for this note only", async () => {
  const show = await start();
  const project = () => screen.getByRole<HTMLSelectElement>("combobox", { name: "Project" });
  fireEvent.change(project(), { target: { value: "/home/me/shop" } });
  await type("Fix the cart");
  await enter();
  expect(api.manage).toHaveBeenCalledWith("tasks", { project: "/home/me/shop", text: "Fix the cart" });
  await show(false);
  await show(true);
  expect(project().value).toBe("/home/me/blog");
});

test("what is typed survives closing, and a refusal", async () => {
  const show = await start();
  await type("Fix the cart");
  await show(false);
  await show(true);
  vi.mocked(api.manage).mockRejectedValue(new Error("No such folder"));
  await enter();
  expect(screen.getByRole("alert").textContent).toBe("No such folder");
  expect(line().value).toBe("Fix the cart");
  expect(onClose).not.toHaveBeenCalled();
});

test("a list can become one task for each item", async () => {
  vi.mocked(api.splitTasks).mockResolvedValue({ act: "Add 2 tasks", titles: ["one", "two"], left: "1 item already ticked, left out" });
  await start();
  await type("one line");
  expect(api.splitTasks).not.toHaveBeenCalled();
  const text = "- one\n- two\n- [x] old";
  await type(text);
  expect(screen.getAllByRole("listitem").map((one) => one.textContent)).toEqual(["one", "two"]);
  expect(screen.getByText("1 item already ticked, left out")).toBeTruthy();
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Add 2 tasks" })));
  expect(api.manage).toHaveBeenCalledWith("tasks/each", { project: "/home/me/blog", text });
});
