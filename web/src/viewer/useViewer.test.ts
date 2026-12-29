import { act, renderHook } from "@testing-library/react";
import { expect, test } from "vitest";
import type { Item } from "../api/types";
import { makeItem, makePage } from "../testing-items";
import { useViewer } from "./useViewer";

const watch = (item: Item) => renderHook((now: Item) => useViewer(now), { initialProps: item });
const made = (at: number, ...pages: Item["pages"]) => makeItem({ pages, pages_at: at });

test("what is ready opens by itself, not while the agent works", () => {
  const running = { bucket: "running", tone: "running", sign: "work", label: "", badge: "" } as const;
  const { result, rerender } = watch({ ...made(1, makePage("a.html")), standing: running });
  expect(result.current.view).toBeNull();
  rerender(made(1, makePage("a.html")));
  expect(result.current.view?.path).toBe("a.html");
});

test("once closed it stays closed, until something new is made", () => {
  const { result, rerender } = watch(made(1, makePage("a.html")));
  act(() => result.current.close());
  rerender(made(1, makePage("a.html")));
  expect(result.current.view).toBeNull();
  rerender(made(2, makePage("a.html")));
  expect(result.current.view?.path).toBe("a.html");
});

test("the shown page stays, unless another one answers the last request", () => {
  const [a, b] = [makePage("a.html"), makePage("b.html")];
  const { result, rerender } = watch(made(1, a, b));
  act(() => result.current.show("b.html"));
  const before = result.current.view?.version;
  rerender(made(2, a, b));
  expect(result.current.view?.path).toBe("b.html");
  expect(result.current.view?.version).not.toBe(before);
  rerender(made(3, { ...a, fresh: true }, b));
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
