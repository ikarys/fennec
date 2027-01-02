import type { Frame } from "../api/types";
import { Fold } from "../ui/Fold";
import { Markdown } from "../ui/Markdown";
import { CheckCommand } from "./CheckCommand";

/** Props for the parts of a plan. */
export interface PlanPartProps {
  frame: Frame;
  /** A team does it. */
  team: boolean;
}

/** What the plan gives, and what to know before. */
export function Goal({ frame, team }: PlanPartProps) {
  return (
    <>
      <p className="sheet__goal">
        <Markdown text={frame.goal} inline />
      </p>
      {frame.brief !== "" && (
        <>
          <h3>{team ? "What everyone must know" : "What to know"}</h3>
          <Markdown text={frame.brief} />
        </>
      )}
    </>
  );
}

/** How one knows that it is done. */
export function Proof({ frame }: Pick<PlanPartProps, "frame">) {
  return (
    <>
      {frame.proof !== "" && (
        <>
          <h3>How you will know it is done</h3>
          <p>
            <Markdown text={frame.proof} inline />
          </p>
        </>
      )}
      {frame.check !== "" && (
        <div className="sheet__soft">
          Checked by a command that Fennec runs itself:
          <CheckCommand command={frame.check} />
        </div>
      )}
    </>
  );
}

/** What it will not do. */
export function Limits({ frame, team }: PlanPartProps) {
  if (frame.limits.length === 0) return null;
  return (
    <>
      <h3>{team ? "Our limits" : "My limits"}</h3>
      <ul>
        {frame.limits.map((limit) => (
          <li key={limit}>{limit}</li>
        ))}
      </ul>
    </>
  );
}

/** The plan once it was approved: to read again, out of the way. */
export function Agreed({ frame, team }: PlanPartProps) {
  return (
    <Fold summary="What was agreed">
      <div className="sheet">
        <Goal frame={frame} team={team} />
        <Proof frame={frame} />
        <Limits frame={frame} team={team} />
      </div>
    </Fold>
  );
}
