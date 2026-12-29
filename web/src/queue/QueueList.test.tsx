import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { makeEntry, makeQueue } from "../testing-items";
import { QueueList } from "./QueueList";

const needs = { bucket: "needs", tone: "needs", label: "Needs you", badge: "" } as const;
const { groups } = makeQueue([makeEntry("c_1", { standing: needs, hint: "Which colour?" }), makeEntry("c_2")], "needs");

test("a line opens its conversation, and says what it waits for", () => {
  const onOpen = vi.fn<(id: string) => void>();
  render(<QueueList groups={groups} current="c_2" mixed empty="" onOpen={onOpen} />);
  fireEvent.click(screen.getByText(/Which colour/));
  expect(onOpen).toHaveBeenCalledWith("c_1");
  expect(document.querySelector("[aria-current]")?.textContent).toContain("Title of c_2");
});

test("a folded group stays folded", () => {
  const list = <QueueList groups={groups} current={null} mixed={false} empty="" onOpen={() => undefined} />;
  const { unmount } = render(list);
  fireEvent.click(screen.getByRole("button", { name: /Group/ }));
  unmount();
  render(list);
  expect(screen.queryByText("Title of c_1")).toBeNull();
});
