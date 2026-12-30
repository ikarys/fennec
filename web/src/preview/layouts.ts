import { useState } from "react";
import type { IconName } from "../ui/Icon";

/** How the list of what can be looked at is laid out. */
export type Layout = "list" | "icons" | "large";

/** What the user reads for each layout, with its drawing. */
export const LAYOUTS: Record<Layout, { label: string; icon: IconName }> = {
  list: { label: "List", icon: "list" },
  icons: { label: "Icons", icon: "grid" },
  large: { label: "Large icons", icon: "tiles" },
};

/** Name under which it is remembered. */
const KEPT = "shelfLayout";

/** The layout, remembered on this browser only, and what changes it. */
export function useLayout(): [Layout, (layout: Layout) => void] {
  const [layout, setLayout] = useState<Layout>(() => {
    const kept = localStorage.getItem(KEPT);
    return kept === "icons" || kept === "large" ? kept : "list";
  });
  const lay = (next: Layout): void => {
    localStorage.setItem(KEPT, next);
    setLayout(next);
  };
  return [layout, lay];
}
