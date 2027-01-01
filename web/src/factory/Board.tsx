import { useState } from "react";
import type { Line, Shelf } from "../api/factory-types";
import { Icon } from "../ui/Icon";
import { age, ago } from "../ui/text";
import { CleanButton, LineActs, LineState } from "./LineParts";
import type { LineHandlers } from "./LineParts";
import "./Board.css";

/** Props for {@link Board}. */
export interface BoardProps extends LineHandlers {
  shelves: Shelf[];
  /** Puts what is done out of sight. */
  onClear: () => void;
}

/** The tasks by shelf, folded or open as the user left them. */
export function Board({ shelves, onClear, onOpen, onAct, onTick }: BoardProps) {
  const [turned, setTurned] = useState<ReadonlySet<string>>(() => new Set());
  const toggle = (key: string): void => {
    setTurned((now) => {
      const next = new Set(now);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  };
  return (
    <div className="board">
      {shelves.map((shelf) => {
        const folded = turned.has(shelf.key) ? !shelf.folded : shelf.folded;
        return (
          <section key={shelf.key} className="board__project" aria-label={shelf.name}>
            <header className="board__top">
              <button type="button" className="board__head" aria-expanded={!folded} onClick={() => toggle(shelf.key)}>
                <Icon name="chevron" />
                {shelf.name}
                <span className="board__sum">{shelf.calls ? <em>{shelf.sum}</em> : shelf.sum}</span>
              </button>
              {shelf.key === "done" && <CleanButton onPress={onClear} />}
            </header>
            {!folded && (
              <ul>
                {shelf.lines.map((line) => (
                  <BoardLine key={line.task || line.id} line={line} onOpen={onOpen} onAct={onAct} onTick={onTick} />
                ))}
              </ul>
            )}
          </section>
        );
      })}
    </div>
  );
}

/** One line of the list: tick, what opens, where it stands, when, then what can be done. */
function BoardLine({ line, onOpen, onAct, onTick }: { line: Line } & LineHandlers) {
  const firstNote = line.note.split("\n")[0] ?? "";
  const inside = (
    <>
      <span className="todo__title">
        {line.title}
        {firstNote !== "" && <small>{firstNote}</small>}
        {line.project !== "" && <small>{line.project}</small>}
      </span>
      <LineState line={line} />
      <span className="todo__time" title={ago(line.since || line.at)}>
        {(line.since || line.at) > 0 && age(line.since || line.at)}
      </span>
    </>
  );
  return (
    <li className={`todo todo--${line.calls ? "needs" : line.done ? "done" : "calm"}`}>
      {line.task === "" ? (
        <span className="todo__tick todo__tick--none" />
      ) : (
        <button
          type="button"
          className="todo__tick"
          role="checkbox"
          aria-checked={line.done}
          title={line.done ? "Not done after all" : "Mark as done"}
          aria-label={`${line.done ? "Not done after all" : "Mark as done"}: ${line.title}`}
          onClick={() => onTick(line)}
        >
          <span>
            <Icon name="check" />
          </span>
        </button>
      )}
      {line.opens || line.task !== "" ? (
        <button type="button" className="todo__open" onClick={() => onOpen(line)}>
          {inside}
        </button>
      ) : (
        <div className="todo__open">{inside}</div>
      )}
      <LineActs line={line} onAct={onAct} onTick={onTick} />
    </li>
  );
}
