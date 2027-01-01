import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { FilingMenu } from "./FilingMenu";

test("the ticked file says who puts the files there, and is lit when nobody is asked", () => {
  const picks = (on: string) => ["ask", "session"].map((value) => ({ value, label: `Files: ${value}`, on: value === on, off_limits: false }));
  const onPick = vi.fn(async () => undefined);
  const { container, rerender } = render(<FilingMenu picks={picks("ask")} onPick={onPick} />);
  expect(screen.getByTitle("Files: ask")).toBeTruthy();
  expect(container.querySelector(".iconchoice--lit")).toBeNull();
  fireEvent.change(screen.getByRole("combobox"), { target: { value: "session" } });
  expect(onPick).toHaveBeenCalledWith("session");
  rerender(<FilingMenu picks={picks("session")} onPick={onPick} />);
  expect(screen.getByTitle("Files: session")).toBeTruthy();
  expect(container.querySelector(".iconchoice--lit")).toBeTruthy();
});
