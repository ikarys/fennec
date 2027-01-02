import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { RanCommand } from "./RanCommand";

const ran = { output: "", place: "On your machine, in ~/shop", end: "", failed: false, terminal: false };

test("a command shows what it printed, where it ran and how it ended", () => {
  render(<RanCommand command="npm test" look="said" ran={{ ...ran, output: "1 failed", end: "exit code 1", failed: true }} />);
  for (const text of ["npm test", "1 failed", "exit code 1", ran.place]) expect(screen.getByText(text)).toBeTruthy();
  expect(screen.getByLabelText("What it printed").tabIndex).toBe(0);
});

test("one that runs says nothing more", () => {
  const { container } = render(<RanCommand command="npm test" look="said" ran={ran} />);
  expect(container.querySelector("pre, .ran__end")).toBeNull();
});
