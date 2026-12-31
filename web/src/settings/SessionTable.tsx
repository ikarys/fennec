import { useState } from "react";
import type { StorageRow } from "../api/settings-types";
import { Icon } from "../ui/Icon";
import { ago } from "../ui/text";
import "./SessionTable.css";

/** What the lines can be put in the order of. The server gives them by size. */
type By = "size" | "updated";

/** Props for {@link SessionTable}. */
export interface SessionTableProps {
  /** The largest first. */
  rows: StorageRow[];
  /** The ids of the ones that are ticked. */
  ticked: string[];
  onTick: (ids: string[]) => void;
  onOpen: (id: string) => void;
}

/** Sessions to tick, with what each one takes. A click on a title of a column puts them in its order, another one the other way round. */
export function SessionTable({ rows, ticked, onTick, onOpen }: SessionTableProps) {
  const [{ by, up }, setOrder] = useState<{ by: By; up: boolean }>({ by: "size", up: false });
  const down = by === "size" ? rows : rows.toSorted((a, b) => b.updated - a.updated);
  const shown = up ? down.toReversed() : down;
  const free = rows.filter((row) => row.held === "").map((row) => row.id);
  const all = free.length > 0 && free.every((id) => ticked.includes(id));
  const column = (name: By, label: string) => (
    <th scope="col" aria-sort={by !== name ? undefined : up ? "ascending" : "descending"}>
      <button type="button" onClick={() => setOrder({ by: name, up: by === name && !up })}>
        {label}
        {by === name && <Icon name="down" />}
      </button>
    </th>
  );
  return (
    <table className="weights">
      <thead>
        <tr>
          <th scope="col">
            <input
              type="checkbox"
              aria-label="Tick all"
              title="Tick all"
              checked={all}
              ref={(box) => {
                if (box !== null) box.indeterminate = !all && ticked.length > 0;
              }}
              onChange={() => onTick(all ? [] : free)}
            />
          </th>
          <th scope="col">Session</th>
          <th scope="col">Project</th>
          {column("updated", "Last change")}
          {column("size", "Size")}
        </tr>
      </thead>
      <tbody>
        {shown.map(({ id, title, project, updated, archived, held, size, why, width }) => (
          <tr key={id} aria-selected={ticked.includes(id)}>
            <td>
              <input
                type="checkbox"
                aria-label={`Tick ${title || "Untitled"}`}
                title={held}
                disabled={held !== ""}
                checked={ticked.includes(id)}
                onChange={() => onTick(ticked.includes(id) ? ticked.filter((one) => one !== id) : [...ticked, id])}
              />
            </td>
            <td>
              <button type="button" title={title} onClick={() => onOpen(id)}>
                {title || "Untitled"}
              </button>
              {archived && <Icon name="archive" label="Archived" />}
              {why !== "" && <small title={why}>{why}</small>}
            </td>
            <td>{project}</td>
            <td>{ago(updated)}</td>
            <td>
              <span className="weights__bar">
                <i style={{ width: `${width}%` }} />
              </span>
              {size}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
