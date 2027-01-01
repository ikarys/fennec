import { expect, test, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { DiscardDialog } from "./DiscardDialog";

const discard = async (task: boolean, tick: boolean) => {
  const onDiscard = vi.fn(async () => undefined);
  const page = render(<DiscardDialog task={task} onDiscard={onDiscard} onClose={() => undefined} />);
  if (tick) fireEvent.click(screen.getByLabelText(/The task is done/));
  await act(async () => fireEvent.click(screen.getByText("Discard")));
  page.unmount();
  return onDiscard.mock.calls;
};

test("a task goes back to do, unless the user says that it is done", async () => {
  expect(await discard(true, false)).toEqual([[false]]);
  expect(await discard(true, true)).toEqual([[true]]);
});

test("without a task there is nothing to say of it", () => {
  render(<DiscardDialog task={false} onDiscard={async () => undefined} onClose={() => undefined} />);
  expect(screen.queryByRole("checkbox")).toBeNull();
});
