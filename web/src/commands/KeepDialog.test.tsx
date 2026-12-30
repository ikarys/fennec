import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { KeepDialog } from "./KeepDialog";
import type { KeepDialogProps } from "./KeepDialog";

const show = (overrides: Partial<KeepDialogProps> = {}) => {
  const onSave = overrides.onSave ?? vi.fn<KeepDialogProps["onSave"]>().mockResolvedValue("/first-visit");
  const onClose = overrides.onClose ?? vi.fn();
  const rendered = render(
    <KeepDialog text={overrides.text ?? "Fix the page"} project={overrides.project ?? true} onSave={onSave} onClose={onClose} />,
  );
  return { onSave, onClose, ...rendered };
};
const press = (name: string) => act(async () => fireEvent.click(screen.getByRole("button", { name })));
const field = (name: string) => screen.getByRole("textbox", { name });

test("what is sent is trimmed, and the file it will be is shown", async () => {
  const { onSave } = show();
  expect(screen.getByText("$ARGUMENTS is where the words written after the name go.")).toBeTruthy();
  expect(screen.getByRole("radio", { name: "This project" })).toHaveProperty("checked", true);
  fireEvent.change(field("Name"), { target: { value: " first-visit " } });
  expect(screen.getByText(".claude/commands/first-visit.md")).toBeTruthy();
  fireEvent.change(field("What it does"), { target: { value: "  Shown in the list  " } });
  fireEvent.change(field("Prompt"), { target: { value: "  Review the page.  " } });
  await press("Save");
  expect(onSave).toHaveBeenCalledWith({ name: "first-visit", what: "Shown in the list", text: "Review the page.", scope: "project" });
});

test("a refusal keeps what was typed and shows the message", async () => {
  const onSave = vi.fn<KeepDialogProps["onSave"]>().mockRejectedValue(new Error("That name is taken."));
  show({ onSave });
  fireEvent.change(field("Name"), { target: { value: "first-visit" } });
  fireEvent.change(field("What it does"), { target: { value: "Fixes the page" } });
  fireEvent.change(field("Prompt"), { target: { value: "Fix the page" } });
  await press("Save");
  expect(screen.getByRole("alert").textContent).toBe("That name is taken.");
  expect(field("Name")).toHaveProperty("value", "first-visit");
  expect(field("What it does")).toHaveProperty("value", "Fixes the page");
  expect(field("Prompt")).toHaveProperty("value", "Fix the page");
});

test("a session without a folder keeps it for all the projects", async () => {
  const { onSave } = show({ project: false });
  expect(screen.queryByRole("radiogroup")).toBeNull();
  expect(screen.queryByRole("radio")).toBeNull();
  fireEvent.change(field("Name"), { target: { value: "first-visit" } });
  expect(screen.getByText("~/.claude/commands/first-visit.md")).toBeTruthy();
  await press("Save");
  expect(onSave).toHaveBeenCalledWith({ name: "first-visit", what: "", text: "Fix the page\n\n$ARGUMENTS", scope: "user" });
});

test("once saved, it says how to call it", async () => {
  const { onClose, container } = show();
  fireEvent.change(field("Name"), { target: { value: "first-visit" } });
  await press("Save");
  expect(container.textContent).toContain("Saved. Type /first-visit to use it.");
  expect(container.querySelector("code")?.textContent).toBe("/first-visit");
  expect(screen.queryByRole("textbox", { name: "Name" })).toBeNull();
  await press("Close");
  expect(onClose).toHaveBeenCalledTimes(1);
});

test("Save is disabled without a name or without a prompt", () => {
  show();
  expect(screen.getByRole("button", { name: "Save" })).toHaveProperty("disabled", true);
  fireEvent.change(field("Name"), { target: { value: "first-visit" } });
  expect(screen.getByRole("button", { name: "Save" })).toHaveProperty("disabled", false);
  fireEvent.change(field("Prompt"), { target: { value: "   " } });
  expect(screen.getByRole("button", { name: "Save" })).toHaveProperty("disabled", true);
});

test("Enter in a text field saves it", async () => {
  const { onSave } = show();
  fireEvent.change(field("Name"), { target: { value: "first-visit" } });
  await act(async () => fireEvent.keyDown(field("Name"), { key: "Enter" }));
  expect(onSave).toHaveBeenCalledWith({ name: "first-visit", what: "", text: "Fix the page\n\n$ARGUMENTS", scope: "project" });
});
