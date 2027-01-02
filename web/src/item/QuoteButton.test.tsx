import { act, fireEvent, render, screen } from "@testing-library/react";
import { useRef } from "react";
import { expect, test, vi } from "vitest";
import * as quoting from "../composer/quote";
import { QuoteButton } from "./QuoteButton";

function Page() {
  const log = useRef<HTMLElement>(null);
  return (
    <>
      <section ref={log}>
        <QuoteButton within={log} />
        <p data-testid="in">Keep the sort by date?</p>
      </section>
      <p data-testid="out">Elsewhere</p>
    </>
  );
}

/** Selects the words of one paragraph, as a drag over them does. */
const select = (name: string) =>
  act(() => {
    const range = document.createRange();
    range.selectNodeContents(screen.getByTestId(name));
    range.getClientRects = () => [new DOMRect(10, 20, 100, 16)] as unknown as DOMRectList;
    const selection = document.getSelection() as Selection;
    selection.removeAllRanges();
    selection.addRange(range);
    document.dispatchEvent(new Event("selectionchange"));
  });

test("a passage selected in the log is handed to the line, and only there", async () => {
  const quote = vi.spyOn(quoting, "quote");
  render(<Page />);
  expect(screen.queryByRole("button")).toBeNull();
  select("out");
  expect(screen.queryByRole("button")).toBeNull();
  select("in");
  await act(async () => fireEvent.click(screen.getByRole("button", { name: /Reply/ })));
  expect(quote).toHaveBeenCalledWith("Keep the sort by date?", "");
  expect(screen.queryByRole("button")).toBeNull();
});
