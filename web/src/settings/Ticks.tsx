import type { ReactNode } from "react";
import { Acts } from "../ui/Acts";
import type { Act } from "../ui/Acts";
import "./Ticks.css";

/** A list of things the agent has or not. Holds {@link Tick}s. */
export function Ticks({ children }: { children: ReactNode }) {
  return <ul className="ticks">{children}</ul>;
}

/** Props for {@link Tick}. */
export interface TickProps {
  name: string;
  /** A word about it, on one line until it is open. */
  what: ReactNode;
  on: boolean;
  /** What ticking it does. */
  label: string;
  onTick: () => void;
  /** It is open for the first time, or again. */
  onOpen?: () => void;
  acts?: Act[];
  /** Before them, what cannot be told by a drawing. */
  aside?: ReactNode;
  /** What it opens on. */
  children?: ReactNode;
}

/** Something the agent has when it is ticked. It opens on the rest of what there is to know. */
export function Tick({ name, what, on, label, onTick, onOpen, acts = [], aside, children }: TickProps) {
  return (
    <li>
      <input type="checkbox" checked={on} aria-label={label} onChange={onTick} />
      <details onToggle={({ currentTarget }) => currentTarget.open && onOpen?.()}>
        <summary>
          <b>{name}</b> <span>{what}</span>
        </summary>
        {children}
      </details>
      {aside}
      <Acts acts={acts} />
    </li>
  );
}
