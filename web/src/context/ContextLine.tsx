import { useEffect, useRef, useState } from "react";
import type { Gauge } from "../api/types";
import { Icon } from "../ui/Icon";
import { ContextPanel } from "./ContextPanel";
import "./ContextLine.css";

/** Props for {@link ContextLine}. */
export interface ContextLineProps {
  /** The conversation it belongs to. */
  id: string;
  gauge: Gauge;
  /** Its agent answers now: what can be done with the context changes with it. */
  works: boolean;
  /** Sums up the conversation. */
  onCompact: () => Promise<unknown>;
}

/** How full the model is, right above the line one writes in. A click shows what fills it. */
export function ContextLine({ id, gauge, works, onCompact }: ContextLineProps) {
  const [open, setOpen] = useState(false);
  const all = useRef<HTMLDivElement>(null);
  const line = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (event: PointerEvent): void => {
      if (!all.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", away);
    return () => document.removeEventListener("pointerdown", away);
  }, [open]);
  return (
    <div
      ref={all}
      className="context"
      onKeyDown={(event) => {
        if (event.key !== "Escape" || !open) return;
        event.stopPropagation();
        setOpen(false);
        line.current?.focus();
      }}
    >
      {open && <ContextPanel id={id} version={`${JSON.stringify(gauge)} ${works}`} onCompact={onCompact} />}
      <button
        ref={line}
        type="button"
        className="context__line"
        aria-expanded={open}
        title={open ? "Hide the detail" : "What the context is made of"}
        onClick={() => setOpen(!open)}
      >
        <Level gauge={gauge} />
        <span className="context__cost" title="Tokens read and written since the start of the session. Reused: what the model server had not to read again">
          {gauge.cost}
        </span>
        <Icon name="chevron" />
      </button>
    </div>
  );
}

/** What the line says of the level. */
function Level({ gauge: { held, level, sums_up: sumsUp } }: { gauge: Gauge }) {
  if (sumsUp) {
    return (
      <span className="context__said" role="status">
        <Icon name="work" spins />
        Summing up the conversation…
      </span>
    );
  }
  if (level === null) {
    return (
      <span>
        <b>{held}</b> tokens of context
      </span>
    );
  }
  return (
    <>
      <span className="gauge" data-tight={level.is_tight || undefined}>
        <u style={{ left: `${level.tight}%` }} />
        <i style={{ width: `${level.used}%` }} />
      </span>
      <b>{held}</b>
      {level.is_tight && (
        <span className="context__said context__said--tight">
          <Icon name="warning" />
          It sums up before its next answer
        </span>
      )}
    </>
  );
}
