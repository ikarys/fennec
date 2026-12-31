import type { Doings } from "../api/step-types";
import type { DoneTask, Progress, Task, TaskStatus } from "../api/types";
import { Portrait } from "../factory/Portrait";
import { LiveSteps } from "../steps/LiveSteps";
import { WorkFold } from "../steps/WorkFold";
import { Fold } from "../ui/Fold";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import { Look } from "../ui/Look";
import "./Tasks.css";

/** How each state of a task is drawn and said. */
const STATES: Record<TaskStatus, { icon: IconName; word: string }> = {
  todo: { icon: "clock", word: "to do" },
  doing: { icon: "work", word: "now" },
  done: { icon: "done", word: "done" },
  blocked: { icon: "question", word: "needs you" },
  failed: { icon: "close", word: "failed" },
  dropped: { icon: "minus", word: "dropped" },
};

/** Props for {@link TaskTitle}. */
export interface TaskTitleProps {
  task: Task;
}

/** A task, which opens on what it gave, or on what will show that it is done. */
export function TaskTitle({ task }: TaskTitleProps) {
  const more = (task.status === "done" && task.summary) || task.proof;
  if (more === "") return <span>{task.title}</span>;
  return (
    <Fold summary={task.title}>
      <p className="task__more">{more}</p>
    </Fold>
  );
}

/** Props for {@link Track}. */
export interface TrackProps {
  progress: Progress;
  /** Said on the right: since when, or how long. */
  time: string;
}

/** How far a work is, on one line. */
export function Track({ progress, time }: TrackProps) {
  return (
    <div>
      <span className="track" aria-hidden="true">
        {progress.marks.map((mark, at) => (
          <i key={at} className={`track__step track__step--${mark}`} />
        ))}
      </span>
      <span className="track__where">
        <span>{progress.text}</span>
        <span>{time}</span>
      </span>
    </div>
  );
}

/** Props for {@link TaskList}. */
export interface TaskListProps {
  progress: Progress;
  /** What is being done for the current one, `null` when nothing is. */
  live?: Doings | null;
}

/** The tasks of a work, as they stand, each with what was done for it. */
export function TaskList({ progress, live = null }: TaskListProps) {
  return (
    <ul className="tasks">
      {progress.tasks.map((task, at) => (
        <TaskRow key={task.id} task={task} current={at === progress.current} live={at === progress.current ? live : null} />
      ))}
    </ul>
  );
}

/** Props for {@link TaskRow}. */
interface TaskRowProps {
  task: DoneTask;
  current: boolean;
  live: Doings | null;
}

/** One task of the list. */
function TaskRow({ task, current, live }: TaskRowProps) {
  const { icon, word } = STATES[task.status];
  const troubled = task.status === "blocked" || task.status === "failed" || task.status === "dropped";
  return (
    <li className={`task task--${task.status}`} aria-current={current ? "step" : undefined}>
      <div className="task__line">
        <Icon name={icon} label={word} spins={task.status === "doing"} />
        <div className="task__title">
          <TaskTitle task={task} />
        </div>
        {task.back > 0 && (
          <span className="task__back" title={`Sent back ${task.back}×`}>
            <Icon name="back" label="Sent back" />
            {task.back}
          </span>
        )}
        {troubled && <span className="task__state">{word}</span>}
        {task.after !== "" && <span className="task__wait">after {task.after}</span>}
        {task.shows !== null && <Look sight={task.shows} title={task.title} />}
        {task.hands.length > 0 && (
          <span className="task__hands">
            {task.hands.map(({ face, mark }, at) => (
              <Portrait key={at} face={face} mark={mark} label={face.name} />
            ))}
          </span>
        )}
      </div>
      {task.work !== null && <WorkFold work={task.work} />}
      {live !== null && <LiveSteps doings={live} />}
    </li>
  );
}
