import { useState } from "react";
import type { Line, StepKind } from "../api/step-types";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import { Bits } from "./Bits";
import { Clock } from "./Clock";
import { StepDetail } from "./StepDetail";
import { StepPane } from "./StepPane";
import "./Step.css";

const LOOKS: Record<StepKind, IconName> = {
  think: "clock",
  compact: "log",
  read: "file",
  search: "search",
  write: "edit",
  test: "proof",
  run: "terminal",
  look: "eye",
  draw: "picture",
  ask: "plug",
};

/** Props for {@link Step}. */
export interface StepProps {
  line: Line;
}

/** Something the agent did, in one line. What it showed is under it, once opened. */
export function Step({ line }: StepProps) {
  const { id, kind, state, what, on, gives, time, since, printed } = line;
  /** What the user chose, `null` until then. */
  const [chosen, setChosen] = useState<boolean | null>(null);
  const holds = id !== null || printed !== "";
  const open = holds && (chosen ?? line.open);
  const running = state === "now";
  return (
    <div className={`did did--${state}`} data-step={kind}>
      <button
        type="button"
        className="did__row"
        disabled={!holds}
        aria-expanded={holds ? open : undefined}
        onClick={() => setChosen(!open)}
      >
        <Icon name={running ? "work" : state === "bad" ? "alert" : LOOKS[kind]} spins={running} />
        <span className="did__what">
          {what}{" "}
          {on !== "" && <code title={on}>{on}</code>}
        </span>
        <span className="did__gives">
          <Bits bits={gives} />
          <span className="did__time">{running && since > 0 ? <Clock since={since} /> : time}</span>
        </span>
        <Icon name="chevron" />
      </button>
      {open && (id === null ? <StepPane form="output" text={printed} /> : <StepDetail step={id} />)}
    </div>
  );
}
