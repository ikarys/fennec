import type { ComponentProps } from "react";
import type { Entry } from "../api/types";
import { Icon } from "../ui/Icon";
import { StateIcon } from "../ui/StateIcon";
import { age, ago } from "../ui/text";

/** Props for {@link Leaf}. */
export interface LeafProps {
  entry: Entry;
  current: boolean;
  /** Its app runs. */
  serves: boolean;
  onOpen: (id: string) => void;
  /** What lets it be moved. */
  handle: ComponentProps<"button">;
}

/** One session, on one line. Its drawing says its state, its colour repeats it. */
export function Leaf({ entry, current, serves, onOpen, handle }: LeafProps) {
  const { bucket, tone, sign, label } = entry.standing;
  const about = [label, entry.hint, entry.meta, ago(entry.updated)].filter((part) => part !== "").join(" · ");
  return (
    <li>
      <button
        type="button"
        className={`leaf leaf--${bucket} leaf--${tone}`}
        title={`${entry.title}\n${about}`}
        aria-current={current || undefined}
        data-id={entry.id}
        onClick={() => onOpen(entry.id)}
        {...handle}
      >
        <StateIcon sign={sign} label={label} />
        <span className="leaf__title">{entry.title || "Untitled"}</span>
        {serves && <Icon name="app" label="Its app runs" />}
        <small>{(bucket === "running" && entry.count) || age(entry.updated)}</small>
      </button>
    </li>
  );
}
