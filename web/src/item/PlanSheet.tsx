import type { Frame } from "../api/types";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { Icon } from "../ui/Icon";
import { Markdown } from "../ui/Markdown";
import { TaskTitle } from "./Tasks";
import "./sheets.css";

/** Props for {@link PlanSheet}. */
export interface PlanSheetProps {
  frame: Frame;
  /** The proof command already passes. */
  provesNothing: boolean;
  onGo: () => Promise<unknown>;
  onDrop: () => Promise<unknown>;
}

/** What the agent will do, before it does it. */
export function PlanSheet({ frame, provesNothing, onGo, onDrop }: PlanSheetProps) {
  return (
    <Card
      icon="tasks"
      title="Here is what I will do"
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
        </>
      }
    >
      <div className="sheet">
        <p className="sheet__goal">
          <Markdown text={frame.goal} inline />
        </p>
        {frame.tasks.length > 0 && (
          <>
            <h3>{frame.tasks.length} tasks, in this order</h3>
            <ol className="plan">
              {frame.tasks.map((task) => (
                <li key={task.id}>
                  <TaskTitle task={task} />
                </li>
              ))}
            </ol>
          </>
        )}
        {frame.proof !== "" && (
          <>
            <h3>How you will know it is done</h3>
            <p>
              <Markdown text={frame.proof} inline />
            </p>
          </>
        )}
        {frame.check !== "" && (
          <p className="sheet__soft">
            Checked by a command that Fennec runs itself: <code>{frame.check}</code>
          </p>
        )}
        {provesNothing && (
          <p className="sheet__warn">
            <Icon name="warning" />
            This check already passes today, so it proves nothing.
          </p>
        )}
        {frame.limits.length > 0 && (
          <>
            <h3>My limits</h3>
            <ul>
              {frame.limits.map((limit) => (
                <li key={limit}>{limit}</li>
              ))}
            </ul>
          </>
        )}
      </div>
    </Card>
  );
}
