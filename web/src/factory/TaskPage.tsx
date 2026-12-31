import { useState } from "react";
import type { Give, Line, TaskSheet } from "../api/factory-types";
import { Button } from "../ui/Button";
import { Field } from "../ui/Field";
import { Icon } from "../ui/Icon";
import { GiveOptions } from "./GiveLine";
import { LineState } from "./LineParts";
import "./TaskPage.css";

/** Props for {@link TaskPage}. */
export interface TaskPageProps {
  task: TaskSheet;
  give: Give;
  onChange: (change: { title?: string; note?: string; project?: string }) => Promise<unknown>;
  onGive: (to: string) => Promise<unknown>;
  onOpen: (line: Line) => void;
}

/** The page of a task: its words, where it belongs, where it stands, and who takes it. */
export function TaskPage({ task, give, onChange, onGive, onOpen }: TaskPageProps) {
  const [picked, setPicked] = useState("");
  // It is already for nobody.
  const takers = give.to.filter((one) => one.kind !== "later");
  const who = (takers.find((one) => one.id === picked) ?? takers[0])?.id ?? "";
  return (
    <div className="sheet">
      <div className="sheet__title">
        <Field label="Title" long value={task.title} onSave={(value) => onChange({ title: value })} />
      </div>
      <div className="sheet__note">
        <Field
          label="Note"
          long
          value={task.note}
          placeholder="What to know, what you expect. Whoever takes it reads it."
          onSave={(value) => onChange({ note: value })}
        />
      </div>
      <div className="sheet__row">
        <b>Project</b>
        {task.movable ? (
          <span className="give">
            <select
              aria-label="Project"
              value={task.folder}
              onChange={(event) => void onChange({ project: event.target.value })}
            >
              {give.projects.map((project) => (
                <option key={project.key} value={project.folder}>
                  {project.label}
                </option>
              ))}
            </select>
          </span>
        ) : (
          <span>{give.projects.find((project) => project.folder === task.folder)?.label ?? task.folder}</span>
        )}
      </div>
      <div className="sheet__row">
        <b>State</b>
        <LineState line={task.line} />
        {task.line.opens && (
          <Button kind="plain" onPress={() => onOpen(task.line)}>
            Open
          </Button>
        )}
      </div>
      {task.movable && !task.done && (
        <div className="sheet__row">
          <b>Give to</b>
          <span className="give">
            <select aria-label="Who does it" value={who} onChange={(event) => setPicked(event.target.value)}>
              <GiveOptions to={takers} />
            </select>
          </span>
          <Button kind="primary" onPress={() => onGive(who)}>
            <Icon name="send" />
            Give
          </Button>
        </div>
      )}
    </div>
  );
}
