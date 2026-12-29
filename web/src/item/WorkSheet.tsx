import type { Sheet } from "../api/types";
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
    <>
      <Track progress={progress} time={started ? `Started ${ago(started)}` : ""} />
      <section className="now">
        <h2 className={now.title.length > 90 ? "now__title now__title--long" : "now__title"}>{now.title}</h2>
        {now.gives !== "" && <p className="now__gives">{now.gives}</p>}
        <p className="now__step" aria-live="polite">
          {now.step}
        </p>
      </section>
      <TaskList progress={progress} />
    </>
  );
}
