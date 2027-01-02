import type { Doings } from "../api/step-types";
import type { Sheet } from "../api/types";
import { LiveSteps } from "../steps/LiveSteps";
import { WorkFold } from "../steps/WorkFold";
import { Card } from "../ui/Card";
import { ago } from "../ui/text";
import { Agreed } from "./PlanParts";
import { TaskList, Track } from "./Tasks";
import "./sheets.css";

/** Props for {@link WorkSheet}. */
export interface WorkSheetProps {
  sheet: Extract<Sheet, { kind: "work" }>;
  /** A team does it. */
  team: boolean;
  /** What the agent does now, `null` when it does nothing or when what it does is a check. */
  live: Doings | null;
}

/** Where a work is while it runs. */
export function WorkSheet({ sheet: { frame, progress, now, started }, team, live }: WorkSheetProps) {
  const whole = progress.tasks.length === 0;
  return (
    <Card icon="work" title={now.title}>
      <Track progress={progress} time={started ? `Started ${ago(started)}` : ""} />
      <div>
        {now.gives !== "" && <p className="now__gives">{now.gives}</p>}
        {live === null && (
          <p className="now__step" aria-live="polite">
            {now.step}
          </p>
        )}
      </div>
      {whole ? (
        <div>
          {progress.work !== null && <WorkFold work={progress.work} />}
          {live !== null && <LiveSteps doings={live} />}
        </div>
      ) : (
        <TaskList progress={progress} live={live} />
      )}
      <Agreed frame={frame} team={team} />
    </Card>
  );
}
