import { act, renderHook } from "@testing-library/react";
import { expect, test } from "vitest";
import type { Item } from "../api/types";
import { makeItem, makePage } from "../testing-items";
import { usePreview } from "./usePreview";

const watch = (item: Item) => renderHook((now: Item) => usePreview(now), { initialProps: item });
const made = (at: number, ...pages: Item["pages"]) => makeItem({ pages, pages_at: at });

test("it is loaded again once the agent is done, not at each of its steps", () => {
  const running = { bucket: "running", tone: "running", sign: "work", label: "", badge: "" } as const;
  const { result, rerender } = watch(made(1, makePage("a.html")));
  const before = result.current.view?.version;
  rerender({ ...made(2, makePage("a.html")), standing: running });
  expect(result.current.view?.version).toBe(before);
  rerender(made(2, makePage("a.html")));
  expect(result.current.view?.version).not.toBe(before);
});

test("what is shown stays, unless something else answers the last request", () => {
  const [a, b] = [makePage("a.html"), makePage("b.html")];
  const { result, rerender } = watch(made(1, a, b));
  expect(result.current.view?.path).toBe("a.html");
  act(() => result.current.show("b.html"));
  rerender(made(2, a, b));
  expect(result.current.view?.path).toBe("b.html");
  rerender(made(3, a, { ...b, stays: false }));
  expect(result.current.view?.path).toBe("a.html");
  rerender(made(4));
  expect(result.current.view).toBeNull();
});

test("a file the agent speaks of can be shown even when it is not listed", () => {
  const { result } = watch(made(0));
  act(() => result.current.show("notes/a.md"));
  expect(result.current.view?.url).toBe("");
  act(() => result.current.show("old.html"));
  expect(result.current.view?.url).toBe("http://0a.localhost/old.html");
});
