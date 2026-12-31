import { useEffect, useRef } from "react";
import type { ReactNode } from "react";
import { zoom } from "./zoom";
import "./Menu.css";

/** Props for {@link Menu}. */
export interface MenuProps {
  /** Its name. */
  label: string;
  /** What was pressed: it opens beside it. */
  from: Element;
  onClose: () => void;
  children: ReactNode;
}

/** A popover that opens beside what was pressed, and closes when the browser closes it. */
export function Menu({ label, from, onClose, children }: MenuProps) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const menu = ref.current;
    if (menu === null) return;
    menu.showPopover();
    const at = from.getBoundingClientRect();
    const own = menu.getBoundingClientRect();
    const scale = zoom();
    const above = at.bottom + own.height + 4 > window.innerHeight;
    // Held by its bottom: it can grow without covering what was pressed.
    const holds = above && at.top - own.height - 4 >= 8;
    menu.style.left = `${Math.max(8, (at.right - own.width) / scale)}px`;
    if (holds) menu.style.bottom = `${(window.innerHeight - at.top + 4) / scale}px`;
    else menu.style.top = `${above ? 8 : (at.bottom + 4) / scale}px`;
    menu.querySelector<HTMLElement>("button, input")?.focus();
  }, [from]);
  return (
    <div
      ref={ref}
      popover="auto"
      className="menu"
      role="dialog"
      aria-label={label}
      onToggle={(event) => {
        if (event.newState === "closed") onClose();
      }}
    >
      {children}
    </div>
  );
}
