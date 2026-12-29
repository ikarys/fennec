import type { ComponentProps } from "react";
import type { Entry, Sign } from "../api/types";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import { age, ago } from "../ui/text";

/** How each state is drawn. */
const DRAWN: Record<Sign, IconName> = {
  question: "question",
  plan: "tasks",
  start: "play",
  decide: "commit",
  stuck: "alert",
  work: "work",
  wait: "clock",
  done: "done",
  stopped: "stop",
  talk: "talk",
};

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
        <Icon name={DRAWN[sign]} label={label} spins={sign === "work"} />
        <span className="leaf__title">{entry.title || "Untitled"}</span>
        {serves && <Icon name="app" label="Its app runs" />}
        <small>{(bucket === "running" && entry.count) || age(entry.updated)}</small>
      </button>
    </li>
  );
}
