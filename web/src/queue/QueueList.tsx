import { useEffect, useState } from "react";
import type { Entry, Group } from "../api/types";
import { age, ago } from "../ui/text";
import "./QueueList.css";

/** Props for {@link QueueList}. */
export interface QueueListProps {
  groups: Group[];
  /** The open conversation. */
  current: string | null;
  /** Every project is shown: each line says its own. */
  mixed: boolean;
  /** Why nothing is there. */
  empty: string;
  onOpen: (id: string) => void;
}

/** Name under which the folded groups are remembered. */
const FOLDED = "folded";

/** The conversations, grouped by what they ask of the user. */
export function QueueList({ groups, current, mixed, empty, onOpen }: QueueListProps) {
  const [folded, setFolded] = useState(() => new Set((localStorage.getItem(FOLDED) ?? "").split(" ")));
  const fold = (bucket: string): void => {
    const next = new Set(folded);
    if (!next.delete(bucket)) next.add(bucket);
    localStorage.setItem(FOLDED, [...next].join(" "));
    setFolded(next);
  };
  // Follows the open conversation when it changes, never while the user scrolls.
  useEffect(() => {
    document.querySelector(".entry[aria-current]")?.scrollIntoView({ block: "nearest" });
  }, [current]);
  if (groups.length === 0) return <p className="queue__empty">{empty}</p>;
  return groups.map(({ bucket, label, items }) => (
    <section key={bucket}>
      <h3>
        <button type="button" className="queue__head" aria-expanded={!folded.has(bucket)} onClick={() => fold(bucket)}>
          <span>{label}</span>
          <span>{items.length}</span>
        </button>
      </h3>
      {!folded.has(bucket) &&
        items.map((entry) => (
          <QueueLine key={entry.id} entry={entry} current={entry.id === current} mixed={mixed} onOpen={onOpen} />
        ))}
    </section>
  ));
}

interface QueueLineProps {
  entry: Entry;
  current: boolean;
  mixed: boolean;
  onOpen: (id: string) => void;
}

/** One conversation: one line, two when it waits for the user or runs. */
function QueueLine({ entry, current, mixed, onOpen }: QueueLineProps) {
  const { standing } = entry;
  const speaks = standing.bucket === "needs" || standing.bucket === "running";
  return (
    <button
      type="button"
      className="entry"
      title={[entry.meta, ago(entry.updated)].join(" · ")}
      aria-current={current || undefined}
      data-id={entry.id}
      onClick={() => onOpen(entry.id)}
    >
      <span className={`entry__mark entry__mark--${standing.tone} entry__mark--${standing.bucket}`} aria-hidden="true" />
      <span className="entry__title">{entry.title || "Untitled"}</span>
      <span className="entry__age">
        {mixed && <span className="entry__project">{entry.project} · </span>}
        {(standing.bucket === "running" && entry.count) || age(entry.updated)}
      </span>
      {speaks && (
        <span className="entry__state">
          <span className={`tone--${standing.tone}`}>{standing.label}</span>
          {entry.hint !== "" && ` · ${entry.hint}`}
        </span>
      )}
    </button>
  );
}
