import type { Progress, Task, TaskStatus } from "../api/types";
import { Fold } from "../ui/Fold";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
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

/** Props for {@link Tasks}. */
export interface TasksProps {
  progress: Progress;
  /** Said on the right: since when, or how long. */
  time: string;
}

/** How far a work is, on one line that opens on its tasks. */
export function Tasks({ progress, time }: TasksProps) {
  const track = (
    <>
      <span className="track" aria-hidden="true">
        {progress.marks.map((mark, at) => (
          <i key={at} className={`track__step track__step--${mark}`} />
        ))}
      </span>
      <span className="track__where">
        <span>{progress.text}</span>
        <span>{time}</span>
      </span>
    </>
  );
  if (progress.tasks.length === 0) return <div>{track}</div>;
  return (
    <Fold summary={track} hot="t" className="tasks">
      <ul className="tasks__list">
        {progress.tasks.map((task, at) => (
          <TaskRow key={task.id} task={task} current={at === progress.current} />
        ))}
      </ul>
    </Fold>
  );
}

/** One task of the list. */
function TaskRow({ task, current }: TaskTitleProps & { current: boolean }) {
  const { icon, word } = STATES[task.status];
  const troubled = task.status === "blocked" || task.status === "failed" || task.status === "dropped";
  return (
    <li className={`task task--${task.status}`} aria-current={current ? "step" : undefined}>
      <Icon name={icon} label={word} spins={task.status === "doing"} />
      <div className="task__title">
        <TaskTitle task={task} />
      </div>
      {troubled && <span className="task__state">{word}</span>}
    </li>
  );
}
