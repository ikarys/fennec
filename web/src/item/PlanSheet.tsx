import type { Crew, Frame, Pick } from "../api/types";
import { STILL_WAIT } from "../review/AlwaysButton";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { Icon } from "../ui/Icon";
import { plural } from "../ui/text";
import { CrewLine } from "./CrewLine";
import { Goal, Limits, Proof } from "./PlanParts";
import { TaskTitle } from "./Tasks";
import "./sheets.css";

/** Props for {@link PlanSheet}. */
export interface PlanSheetProps {
  frame: Frame;
  /** The proof command already passes. */
  provesNothing: boolean;
  /** The team that will do it, `null` for the agent of the session alone. */
  crew: Crew | null;
  /** Who can put its files in its folder, empty when there is nothing to choose. */
  filing: Pick[];
  onFiling: (filing: string) => Promise<unknown>;
  onGo: () => Promise<unknown>;
  onDrop: () => Promise<unknown>;
}

/** What the agent will do, before it does it. */
export function PlanSheet({ frame, provesNothing, crew, filing, onFiling, onGo, onDrop }: PlanSheetProps) {
  const files = filing.find((pick) => pick.on)?.value;
  return (
    <Card
      icon="tasks"
      title={crew === null ? "Here is what I will do" : `Here is what we will do, with ${crew.flow}`}
      calls
      footer={
        <>
          <Button kind="primary" hot="g" arm onPress={onGo}>
            <Icon name="play" />
            Go
          </Button>
          <Button kind="danger" hot="x" arm onPress={onDrop}>
            <Icon name="close" />
            Drop the plan
          </Button>
          {(files === "ask" || files === "session") && (
            <label className="ahead" title={STILL_WAIT}>
              <input type="checkbox" checked={files === "session"} onChange={(event) => void onFiling(event.target.checked ? "session" : "ask")} />
              Put the files in my folder without asking, in this session
            </label>
          )}
        </>
      }
    >
      <div className="sheet">
        <Goal frame={frame} team={crew !== null} />
        {frame.tasks.length > 0 && (
          <>
            <h3>{crew?.parts || `${plural(frame.tasks.length, "task")}, in this order`}</h3>
            <ol className="plan">
              {frame.tasks.map((task) => (
                <li key={task.id}>
                  <TaskTitle task={task} />
                </li>
              ))}
            </ol>
          </>
        )}
        {crew !== null && (
          <>
            <h3>Who does it</h3>
            <CrewLine legs={crew.legs} />
          </>
        )}
        <Proof frame={frame} />
        {provesNothing && (
          <p className="sheet__warn">
            <Icon name="warning" />
            This check already passes today, so it proves nothing.
          </p>
        )}
        <Limits frame={frame} team={crew !== null} />
      </div>
    </Card>
  );
}
