import type { ComponentProps, KeyboardEvent, ReactNode } from "react";
import type { Holds } from "../api/types";
import { Acts } from "../ui/Acts";
import type { Act } from "../ui/Acts";
import { Icon } from "../ui/Icon";

/** Props for {@link BranchLine}. */
export interface BranchLineProps {
  open: boolean;
  holds: Holds;
  acts: Act[];
  children: ReactNode;
  onFold: () => void;
  onKeyDown?: (event: KeyboardEvent) => void;
  title?: string;
  /** A button of its own, before the others: the last one removes. */
  first?: ReactNode;
  /** What lets it be moved. */
  handle?: ComponentProps<"button">;
}

/** What is inside something that is folded: what waits there comes first. */
export function Sum({ holds }: { holds: Holds }) {
  let said: ReactNode = holds.all;
  if (holds.you > 0) said = <em>{holds.you} for you</em>;
  else if (holds.unseen > 0) said = <em className="tree__new">{holds.unseen} new</em>;
  return (
    <span className="tree__sum">
      {holds.working > 0 && <Icon name="work" label="Working" spins />}
      {said}
    </span>
  );
}

/** A line that folds. What waits inside shows only once it is folded: open, the lines under it say it. */
export function BranchLine({ open, holds, acts, children, onFold, onKeyDown, title, first, handle }: BranchLineProps) {
  return (
    <div className="tree__head">
      <button type="button" className="tree__fold" aria-expanded={open} title={title} onClick={onFold} onKeyDown={onKeyDown} {...handle}>
        <Icon name="chevron" />
        {children}
      </button>
      {first}
      <Acts acts={acts} />
      {!open && <Sum holds={holds} />}
    </div>
  );
}
