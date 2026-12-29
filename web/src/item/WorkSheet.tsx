import type { Sheet } from "../api/types";
import { Card } from "../ui/Card";
import { ago } from "../ui/text";
import { TaskList, Track } from "./Tasks";
import "./sheets.css";

/** Props for {@link WorkSheet}. */
export interface WorkSheetProps {
  sheet: Extract<Sheet, { kind: "work" }>;
}

/** Where a work is while it runs. */
export function WorkSheet({ sheet: { progress, now, started } }: WorkSheetProps) {
  return (
    <Card icon="work" title={now.title}>
      <Track progress={progress} time={started ? `Started ${ago(started)}` : ""} />
      <div>
        {now.gives !== "" && <p className="now__gives">{now.gives}</p>}
        <p className="now__step" aria-live="polite">
          {now.step}
        </p>
      </div>
      <TaskList progress={progress} />
    </Card>
  );
}
