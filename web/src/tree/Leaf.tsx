import type { ComponentProps, ReactNode } from "react";
import type { Entry } from "../api/types";
import { Icon } from "../ui/Icon";
import { StateIcon } from "../ui/StateIcon";
import { age, ago } from "../ui/text";

/** Props for {@link Leaf}. */
export interface LeafProps {
  entry: Entry;
  current: boolean;
  /** It is shown at the side the user is not in: which one. */
  beside: "left" | "right" | null;
  /** Its app runs. */
  serves: boolean;
  /** Opens it, at a message when words were found there. */
  onOpen: (id: string, at?: number) => void;
  /** Opens it beside the one that is open. */
  onBeside: (id: string) => void;
  /** What lets it be moved. */
  handle: ComponentProps<"button">;
  /** What is said of the sessions under it. */
  children?: ReactNode;
}

/** One session, on one line; under it, what was found there, else what it waits for. Its drawing says its state, its colour repeats it. */
export function Leaf({ entry, current, beside, serves, onOpen, onBeside, handle, children }: LeafProps) {
  const { found } = entry;
  const { bucket, tone, sign, label } = entry.standing;
  const about = [label, entry.hint, entry.meta, ago(entry.updated)].filter((part) => part !== "").join(" · ");
  return (
    <button
      type="button"
      className={`leaf leaf--${bucket} leaf--${tone}`}
      title={`${entry.title}\n${about}`}
      aria-current={current || undefined}
      data-beside={beside ?? undefined}
      data-id={entry.id}
      data-at={found?.at}
      onClick={(event) => (event.ctrlKey || event.metaKey ? onBeside(entry.id) : onOpen(entry.id, found?.at))}
      {...handle}
    >
      <StateIcon sign={sign} label={label} />
      <span className="leaf__title">{entry.title || "Untitled"}</span>
      {beside !== null && <span className="leaf__side" role="img" aria-label={`On the ${beside}`} />}
      {serves && <Icon name="app" label="Its app runs" />}
      {entry.care.archived && <Icon name="archive" label="Archived" />}
      {children}
      <small>{tone === "new" ? "new" : (bucket === "running" && entry.count) || age(entry.updated)}</small>
      {found !== null ? (
        <span className="leaf__more">
          {found.before}
          <mark>{found.word}</mark>
          {found.after}
        </span>
      ) : (
        entry.hint !== "" && <span className="leaf__more">{entry.hint}</span>
      )}
    </button>
  );
}
