import type { Line, RowAct } from "../api/factory-types";
import { Icon } from "../ui/Icon";
import { StateIcon } from "../ui/StateIcon";
import { Portrait } from "./Portrait";
import { ROW_ACTS } from "./rowActs";
import "./LineParts.css";

/** What a line of the list and a card do. */
export interface LineHandlers {
  onOpen: (line: Line) => void;
  onAct: (act: RowAct, line: Line, from: Element) => void;
  onTick: (line: Line) => void;
}

/** Props for {@link LineState}. */
export interface LineStateProps {
  line: Line;
}

/** Where a line stands, in words and in a drawing. */
export function LineState({ line }: LineStateProps) {
  return (
    <span className={`todo__state tone--${line.tone ?? "faint"}`} title={line.label}>
      {line.sign !== null && <StateIcon sign={line.sign} />}
      {line.face.face !== "" && <Portrait face={line.face} />}
      <span>{line.label}</span>
    </span>
  );
}

/** Puts what is done out of sight: nothing is removed, so nothing is asked. */
export function CleanButton({ onPress }: { onPress: () => void }) {
  return (
    <button type="button" className="clean" title="Put what is done out of sight. Nothing is removed" onClick={onPress}>
      <Icon name="clean" />
      Clean
    </button>
  );
}

/** Props for {@link LineActs}. */
export interface LineActsProps {
  line: Line;
  onAct: (act: RowAct, line: Line, from: Element) => void;
  onTick?: (line: Line) => void;
  /** A check to mark it done, for a card. */
  ticks?: boolean;
}

/** What can be done with a line, at its end. */
export function LineActs({ line, onAct, onTick, ticks = false }: LineActsProps) {
  return (
    <span className="todo__acts">
      {line.can.map((act) => {
        const { icon, label, danger = false } = ROW_ACTS[act];
        return (
          <button
            key={act}
            type="button"
            className={`act${danger ? " act--removes" : ""}${act === "stop" ? " act--stop" : ""}${act === "give" ? " act--give" : ""}`}
            title={label}
            aria-label={`${label}: ${line.title}`}
            onClick={(event) => onAct(act, line, event.currentTarget)}
          >
            <Icon name={icon} />
          </button>
        );
      })}
      {ticks && line.task !== "" && !line.done && onTick && (
        <button
          type="button"
          className="act"
          title="Mark as done"
          aria-label={`Mark as done: ${line.title}`}
          onClick={() => onTick(line)}
        >
          <Icon name="check" />
        </button>
      )}
    </span>
  );
}
