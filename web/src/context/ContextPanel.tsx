import { useEffect, useState } from "react";
import { getContext } from "../api/client";
import type { ContextRow, Makeup } from "../api/types";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { reason } from "../ui/text";
import "./ContextPanel.css";

/** Props for {@link ContextPanel}. */
export interface ContextPanelProps {
  /** The conversation it belongs to. */
  id: string;
  /** Changes when it must be read again. */
  version: string;
  /** Sums up the conversation. */
  onCompact: () => Promise<unknown>;
}

/** What fills the model, part by part, and the way to make room. */
export function ContextPanel({ id, version, onCompact }: ContextPanelProps) {
  const [made, setMade] = useState<Makeup | null>(null);
  const [trouble, setTrouble] = useState("");
  useEffect(() => {
    let left = false;
    getContext(id).then(
      (now) => {
        if (left) return;
        setMade(now);
        setTrouble("");
      },
      (error: unknown) => !left && setTrouble(reason(error)),
    );
    return () => {
      left = true;
    };
  }, [id, version]);
  return (
    <section className="makeup" aria-label="Context">
      {trouble !== "" && (
        <p className="makeup__foot" role="alert">
          {trouble}
        </p>
      )}
      {made !== null && (
        <>
          <div className="makeup__head">
            <span>
              <b>{made.held}</b> {made.of}
            </span>
            <Button
              kind="plain"
              disabled={made.blocked !== ""}
              title={made.blocked || "Replaces all this by a summary, for the model. The chat stays whole."}
              onPress={onCompact}
            >
              <Icon name="compact" />
              Compact
            </Button>
          </div>
          <ul className="makeup__rows">
            {made.rows.map((row) => (
              <Part key={row.name} row={row} />
            ))}
          </ul>
          <p className="makeup__foot">{made.foot}</p>
        </>
      )}
    </section>
  );
}

/** One part. It unfolds when it says what it is made of. */
function Part({ row }: { row: ContextRow }) {
  const [open, setOpen] = useState(false);
  if (row.rows.length === 0) {
    return (
      <li className={row.free ? "makeup__row makeup__row--free" : "makeup__row"}>
        <i />
        <Figures row={row} />
      </li>
    );
  }
  return (
    <li>
      <button type="button" className="makeup__row" aria-expanded={open} onClick={() => setOpen(!open)}>
        <Icon name="chevron" />
        <Figures row={row} />
      </button>
      {open && (
        <ul>
          {row.rows.map((inside) => (
            <li key={inside.name} className="makeup__row makeup__row--in">
              <i />
              <Figures row={inside} />
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

/** What a part is and what it weighs. */
function Figures({ row: { name, count, size, share, width } }: { row: ContextRow }) {
  return (
    <>
      <span>
        {name}
        {count !== "" && <em>{count}</em>}
      </span>
      <span className="makeup__bar">
        <i style={{ width: `${width}%` }} />
      </span>
      <strong>{size}</strong>
      <small>{share}</small>
    </>
  );
}
