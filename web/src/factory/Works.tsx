import type { Lot, Row, RowAct } from "../api/factory-types";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import { StateIcon } from "../ui/StateIcon";
import { age, ago } from "../ui/text";
import { Portrait } from "./Portrait";
import "./Works.css";

/** What each action is called, and how it is drawn. */
const ACTS: Record<RowAct, { icon: IconName; label: string; danger?: boolean }> = {
  run: { icon: "play", label: "Run it now" },
  first: { icon: "send", label: "Do it first" },
  aside: { icon: "check", label: "Set aside: nothing more to do" },
  stop: { icon: "stop", label: "Stop", danger: true },
  remove: { icon: "drop", label: "Remove", danger: true },
};

/** Props for {@link Works}. */
export interface WorksProps {
  lots: Lot[];
  onOpen: (id: string) => void;
  onAct: (act: RowAct, id: string) => Promise<unknown>;
}

/** The works, in the order the user needs them: what waits for them, what runs, what comes, what is over. */
export function Works({ lots, onOpen, onAct }: WorksProps) {
  return lots.map(({ name, calls, rows }) => (
    <section key={name} className={calls ? "lot lot--calls" : "lot"} aria-label={name}>
      <h3 className="lot__name">
        {name}
        {calls && <em>{rows.length}</em>}
      </h3>
      <ul>
        {rows.map((row) => (
          <WorkLine key={row.id} row={row} onOpen={onOpen} onAct={onAct} />
        ))}
      </ul>
    </section>
  ));
}

/** One work on one line: who has it, where, what it is, then what this moment calls for. */
function WorkLine({ row, onOpen, onAct }: { row: Row } & Pick<WorksProps, "onOpen" | "onAct">) {
  const { id, opens, title, project, face, flow, chain, sign, tone, label, since, at, can } = row;
  const inside = (
    <>
      <span className="work__who">
        <Portrait face={face} />
        {face.name}
      </span>
      <span className="work__where">{project}</span>
      <span className="work__title">{title}</span>
      {chain.length > 0 && (
        <span className="work__chain">
          {chain.map((hand, step) => (
            <Portrait key={step} face={hand.face} mark={hand.mark} label={`${hand.face.name}: ${WORDS[hand.mark]}`} />
          ))}
        </span>
      )}
      <span className={tone === null ? "work__label" : `work__label tone--${tone}`} title={label}>
        {sign !== null && <StateIcon sign={sign} />}
        <span>{label}</span>
      </span>
      <span className="work__time" title={ago(since || at)}>
        {(since || at) > 0 && age(since || at)}
      </span>
    </>
  );
  return (
    <li className="work">
      {opens ? (
        <button type="button" className="work__line" title={flow === "" ? title : `${title}\n${flow}`} onClick={() => onOpen(id)}>
          {inside}
        </button>
      ) : (
        <div className="work__line">{inside}</div>
      )}
      <span className="work__acts">
        {can.map((act) => {
          const { icon, label: name, danger = false } = ACTS[act];
          return (
            <button
              key={act}
              type="button"
              className={danger ? "work__act work__act--danger" : "work__act"}
              title={name}
              aria-label={`${name}: ${title}`}
              onClick={() => void onAct(act, id)}
            >
              <Icon name={icon} />
            </button>
          );
        })}
      </span>
    </li>
  );
}

/** How far a step is, in words. */
const WORDS = { todo: "ahead", now: "now", done: "done", needs: "waits for you", bad: "off track" } as const;
