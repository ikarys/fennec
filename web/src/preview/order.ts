import { useState } from "react";
import type { Page } from "../api/types";
import { nameOf } from "./kinds";

/** What the list of what can be looked at starts with. */
export type Order = "answer" | "newest" | "oldest" | "name";

/** What the user reads for each order. */
export const ORDERS: Record<Order, string> = {
  answer: "Last answer first",
  newest: "Newest first",
  oldest: "Oldest first",
  name: "By name",
};

/** Name under which it is remembered. */
const KEPT = "shelfOrder";

/** Its name without its folders. */
const last = (page: Page): string => nameOf(page).split("/").at(-1) ?? "";

/** By the name of the file, then by its folder. "2" comes before "10". */
const byName = (a: Page, b: Page): number =>
  last(a).localeCompare(last(b), undefined, { numeric: true }) || a.path.localeCompare(b.path);

/** The pages in this order. The server gives them with what answers the last request first. */
export function ordered(pages: Page[], order: Order): Page[] {
  if (order === "answer") return pages;
  if (order === "name") return pages.toSorted(byName);
  return pages.toSorted((a, b) => (order === "newest" ? b.at - a.at : a.at - b.at) || byName(a, b));
}

/** The order, remembered on this browser only, and what changes it. */
export function useOrder(): [Order, (order: Order) => void] {
  const [order, setOrder] = useState<Order>(() => {
    const kept = localStorage.getItem(KEPT) ?? "";
    return Object.hasOwn(ORDERS, kept) ? (kept as Order) : "answer";
  });
  const sort = (next: Order): void => {
    localStorage.setItem(KEPT, next);
    setOrder(next);
  };
  return [order, sort];
}
