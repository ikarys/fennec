import type { ComponentProps, KeyboardEvent, ReactNode } from "react";
import type { Holds } from "../api/types";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";

/** Something to do on a branch. */
export interface BranchAct {
  icon: IconName;
  /** What it does, in words. */
  label: string;
  onPress: () => void;
  /** Whether it is on, for one that stays so. */
  on?: boolean;
  /** It takes something away. */
  removes?: boolean;
}

/** Props for {@link BranchLine}. */
export interface BranchLineProps {
  open: boolean;
  holds: Holds;
  acts: BranchAct[];
  children: ReactNode;
  onFold: () => void;
  onKeyDown?: (event: KeyboardEvent) => void;
  title?: string;
  /** What lets it be moved. */
  handle?: ComponentProps<"button">;
}

/** What is inside something that is folded: what waits there comes first. */
export function Sum({ holds }: { holds: Holds }) {
  return (
    <span className="tree__sum">
      {holds.working > 0 && <Icon name="work" label="Working" spins />}
      {holds.you > 0 ? <em>{holds.you} for you</em> : holds.all}
    </span>
  );
}

/** A line that folds. What waits inside shows only once it is folded: open, the lines under it say it. */
export function BranchLine({ open, holds, acts, children, onFold, onKeyDown, title, handle }: BranchLineProps) {
  return (
    <div className="tree__head">
      <button type="button" className="tree__fold" aria-expanded={open} title={title} onClick={onFold} onKeyDown={onKeyDown} {...handle}>
        <Icon name="chevron" />
        {children}
      </button>
      {acts.map(({ icon, label, onPress, on, removes }) => (
        <button
          key={icon}
          type="button"
          className={removes ? "tree__act tree__act--removes" : "tree__act"}
          title={label}
          aria-label={label}
          aria-pressed={on}
          onClick={onPress}
        >
          <Icon name={icon} />
        </button>
      ))}
      {!open && <Sum holds={holds} />}
    </div>
  );
}
