import type { ReactNode } from "react";
import type { Face, FlowEdit, FlowSheet } from "../api/factory-types";
import { Portrait } from "../factory/Portrait";
import { Button } from "../ui/Button";
import { Field } from "../ui/Field";
import { Icon } from "../ui/Icon";
import { linkId, START } from "./draw";

/** Props for {@link PickedStrip}. */
export interface PickedStripProps {
  flow: FlowSheet;
  /** The step or the link that is selected, "" for none. */
  picked: string;
  onEdit: (edit: FlowEdit) => Promise<unknown>;
}

/** What is selected on the canvas, to change it. */
export function PickedStrip({ flow: { canvas, people }, picked, onEdit }: PickedStripProps) {
  const step = canvas.steps.find((one) => one.id === picked);
  const link = canvas.links.find((one) => linkId(one) === picked);
  const nameOf = (id: string): string =>
    canvas.steps.find((one) => one.id === id)?.face?.name ?? (id === START ? "Your request" : "You");
  if (step?.face) {
    const { id, who, does, face } = step;
    return (
      <Strip>
        <Portrait face={face} />
        <select aria-label="Who" value={who} onChange={(event) => void onEdit({ do: "set", id, who: event.target.value, does })}>
          {(people.some((one) => one.id === who) ? people : [{ ...face, id: who }, ...people]).map((one: Face) => (
            <option key={one.id} value={one.id}>
              {one.name}, {one.role}
            </option>
          ))}
        </select>
        <Field
          key={id}
          label="What it does"
          value={does}
          placeholder="What it does with the work"
          onSave={(said) => onEdit({ do: "set", id, who, does: said })}
        />
        <label>
          <input type="checkbox" checked={step.each ?? false} onChange={(event) => void onEdit({ do: "each", id, each: event.target.checked })} />
          For each {canvas.part}
        </label>
        <label>
          If refused
          <select
            value={canvas.links.find((one) => one.back && one.from === id)?.to ?? ""}
            onChange={(event) => void onEdit({ do: "refuse", from: id, to: event.target.value })}
          >
            <option value="">It never refuses</option>
            {canvas.steps
              .filter((one) => step.back.includes(one.id))
              .map((one) => (
                <option key={one.id} value={one.id}>
                  Back to {nameOf(one.id)}: {one.does}
                </option>
              ))}
          </select>
        </label>
        <Drop what="step" onPress={() => onEdit({ do: "remove", steps: [id], links: [] })} />
      </Strip>
    );
  }
  if (link !== undefined) {
    const { from, to, back } = link;
    return (
      <Strip>
        <Icon name={back ? "back" : "workflow"} />
        <span>
          {back ? `What ${nameOf(from)} refuses goes back to ${nameOf(to)}` : `${nameOf(from)} hands the work to ${nameOf(to)}`}
        </span>
        <Drop what="link" onPress={() => onEdit({ do: "remove", steps: [], links: [{ from, to, back }] })} />
      </Strip>
    );
  }
  return (
    <Strip>
      <span className="canvas__hint">
        Press a step to change it. Drag from a dot to link two steps, or let go on nothing to add someone there. After 2 refusals,
        the work calls you.
      </span>
    </Strip>
  );
}

/** The line itself. */
function Strip({ children }: { children: ReactNode }) {
  return <div className="canvas__strip">{children}</div>;
}

/** Takes what is selected out of the workflow. */
function Drop({ what, onPress }: { what: "step" | "link"; onPress: () => Promise<unknown> }) {
  return (
    <Button kind="danger" onPress={onPress}>
      <Icon name="drop" />
      Remove {what}
    </Button>
  );
}
