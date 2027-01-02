import { act, renderHook } from "@testing-library/react";
import { expect, test } from "vitest";
import type { Item } from "../api/types";
import { makeBoard, makeItem, makePage } from "../testing-items";
import { usePreview } from "./usePreview";

const watch = (item: Item) => renderHook((now: Item) => usePreview(now), { initialProps: item });
const made = (at: number, ...pages: Item["pages"]) => makeItem({ pages, pages_at: at });

test("it is loaded again once the agent is done, not at each of its steps", () => {
  const running = { bucket: "running", tone: "running", sign: "work", label: "", badge: "" } as const;
  const { result, rerender } = watch(made(1, makePage("a.html")));
  act(() => result.current.show("a.html"));
  const before = result.current.view?.version;
  rerender({ ...made(2, makePage("a.html")), standing: running });
  expect(result.current.view?.version).toBe(before);
  rerender(made(2, makePage("a.html")));
  expect(result.current.view?.version).not.toBe(before);
});

test("a file opens by itself when it is alone, an app never does", () => {
  expect(watch(made(1, makePage("a.html"))).result.current.view?.path).toBe("a.html");
  expect(watch(made(1, { ...makePage("preview.sh"), kind: "app" })).result.current.view).toBeNull();
});

test("with several nothing opens by itself, and what is picked stays as long as it is there", () => {
  const [a, b] = [makePage("a.html"), makePage("b.html")];
  const { result, rerender } = watch(made(1, a, b));
  expect(result.current.view).toBeNull();
  rerender(made(2, a, b));
  expect(result.current.view).toBeNull();
  act(() => result.current.show("b.html"));
  rerender(made(3, a, b));
  expect(result.current.view?.path).toBe("b.html");
  rerender(made(4, a, makePage("c.html")));
  expect(result.current.view).toBeNull();
});

test("a file the agent speaks of can be shown even when it is not listed", () => {
  const { result } = watch(made(0));
  act(() => result.current.show("notes/a.md"));
  expect(result.current.view?.url).toBe("");
  act(() => result.current.show("old.html"));
  expect(result.current.view?.url).toBe("http://0a.localhost/old.html");
});

test("a screen of a mock-up stays open as long as it is there", () => {
  const { result, rerender } = watch(made(1, makeBoard("home", "basket")));
  const basket = ".fennec/mockups/shop/basket.html";
  act(() => result.current.show(basket));
  expect(result.current.view?.url).toBe(`http://0a.localhost/${basket}`);
  rerender(made(2, makeBoard("home", "basket")));
  expect(result.current.view?.path).toBe(basket);
  rerender(made(3, makeBoard("home")));
  expect(result.current.view).toBeNull();
});
