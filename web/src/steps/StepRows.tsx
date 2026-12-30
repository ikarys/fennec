import type { WorkRow } from "../api/step-types";
import { Markdown } from "../ui/Markdown";
import { Step } from "./Step";
import "./StepRows.css";

/** Props for {@link StepRows}. */
export interface StepRowsProps {
  /** Oldest first. */
  rows: WorkRow[];
  /** The last one happens now. */
  live?: boolean;
}

/** What the agent said and did, one line each, in the order it happened. */
export function StepRows({ rows, live = false }: StepRowsProps) {
  return (
    <div className="steps">
      {rows.map((row, at) =>
        // Lines are only added at the end: the place names them.
        row.row === "step" ? (
          <Step key={at} line={row} />
        ) : (
          <div key={at} className={live && at === rows.length - 1 ? "steps__words steps__words--live" : "steps__words"}>
            <Markdown text={row.text} />
          </div>
        ),
      )}
    </div>
  );
}
