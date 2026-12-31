import { useState } from "react";
import type { Board, BoardPiece } from "../api/types";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { Icon } from "../ui/Icon";
import { Look } from "../ui/Look";
import { Markdown } from "../ui/Markdown";
import { plural } from "../ui/text";
import "./ResultBoard.css";

/** What the user says of the result: all is kept, or these parts are done again. */
export type Verdict = { good: true } | { redo: { part: string; why: string }[] };

/** Props for {@link ResultBoard}. */
export interface ResultBoardProps {
  board: Board;
  onVerdict: (verdict: Verdict) => Promise<unknown>;
}

/** All a team made, at once: the user keeps it, or picks what is done again and says why. */
export function ResultBoard({ board: { heading, asks, pieces, pictures, reference, unit, then, keep }, onVerdict }: ResultBoardProps) {
  /** What is to change in each piece that is sent back, by its id. */
  const [redo, setRedo] = useState<Record<string, string>>({});
  const parts = Object.keys(redo).length;
  const left = pieces.length - parts;
  const write = (id: string, why: string): void => setRedo((now) => ({ ...now, [id]: why }));
  const tick = (id: string, on: boolean): void =>
    setRedo((now) => (on ? { ...now, [id]: "" } : Object.fromEntries(Object.entries(now).filter(([one]) => one !== id))));
  const again = (): Promise<unknown> => onVerdict({ redo: Object.entries(redo).map(([part, why]) => ({ part, why: why.trim() })) });
  const kept = (
    <Button kind={parts > 0 ? "plain" : "primary"} hot="g" arm onPress={() => onVerdict({ good: true })}>
      <Icon name="check" />
      {keep}
    </Button>
  );
  const whole = unit === "";
  const change = redo[""] ?? "";
  return (
    <Card
      icon={pictures ? "picture" : "tasks"}
      title={heading}
      calls
      wide
      footer={
        whole ? (
          <>
            {change.trim() === "" && kept}
            <input type="text" className="pieces__why" aria-label="What should change?" placeholder="What should change?" value={change} onChange={(event) => (event.target.value === "" ? tick("", false) : write("", event.target.value))} />
            <Button kind={change.trim() === "" ? "plain" : "primary"} disabled={change.trim() === ""} onPress={again}>
              <Icon name="reload" />
              Do it again
            </Button>
          </>
        ) : parts === 0 ? (
          <>
            {kept}
            <span className="pieces__soft">Or tick what should be redone.</span>
          </>
        ) : (
          <>
            <Button kind="primary" onPress={again}>
              <Icon name="reload" />
              Redo {plural(parts, unit)}
            </Button>
            <span className="pieces__soft">
              {[left > 0 && `The other ${left === 1 ? "one stays as it is" : `${left} stay as they are`}`, then].filter(Boolean).join(", then ")}
            </span>
          </>
        )
      }
    >
      {asks !== "" && (
        <p>
          <Markdown text={asks} inline />
        </p>
      )}
      <ul className={pictures ? "pieces" : "pieces pieces--lines"}>
        {pieces.map((piece, at) => (
          <Piece
            key={piece.id}
            piece={piece}
            name={whole ? piece.title : `${at + 1}. ${piece.title}`}
            pictures={pictures}
            reference={reference}
            why={whole ? undefined : (redo[piece.id] ?? null)}
            onTick={(on) => tick(piece.id, on)}
            onWhy={(why) => write(piece.id, why)}
          />
        ))}
      </ul>
    </Card>
  );
}

/** Props for {@link Piece}. */
interface PieceProps {
  piece: BoardPiece;
  name: string;
  /** All of them are pictures: each one is a tile. */
  pictures: boolean;
  reference: Board["reference"];
  /** What is to change in it, `null` when it stays. Without it, it cannot be picked alone. */
  why: string | null | undefined;
  onTick: (on: boolean) => void;
  onWhy: (why: string) => void;
}

/** One of them: what it shows, what was said of it, and whether it is done again. */
function Piece({ piece: { title, note, done, shows }, name, pictures, reference, why, onTick, onWhy }: PieceProps) {
  const look = shows !== null && <Look sight={shows} title={title} large={pictures || !shows.picture} from={reference} />;
  return (
    <li className="piece">
      {pictures && look}
      <div className="piece__line">
        <span>{name}</span>
        {!pictures && look}
        {why !== undefined && (
          <label title="Do this one again">
            <input type="checkbox" aria-label={`Redo ${title}`} checked={why !== null} onChange={(event) => onTick(event.target.checked)} />
            Redo
          </label>
        )}
      </div>
      {note !== "" && (
        <p className={done ? "piece__note" : "piece__note piece__note--doubt"} title={pictures ? note : undefined}>
          <Icon name={done ? "done" : "warning"} label={done ? "Done" : "Not done"} />
          <Markdown text={note} inline />
        </p>
      )}
      {typeof why === "string" && (
        <input type="text" className="pieces__why" autoFocus aria-label={`What should change in ${title}?`} placeholder="What should change?" value={why} onChange={(event) => onWhy(event.target.value)} />
      )}
    </li>
  );
}
