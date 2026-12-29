import type { Face } from "../api/factory-types";
import { Portrait } from "../factory/Portrait";

/** Props for {@link CrewBar}. */
export interface CrewProps {
  people: Face[];
  onPick: (who: string) => void;
}

/** Who can be added: pressed, they come after what is selected; dragged, they go where they are let go. */
export function CrewBar({ people, onPick }: CrewProps) {
  return people.map((face) => (
    <button
      key={face.id}
      type="button"
      className="crew"
      draggable
      aria-label={`Add ${face.name}`}
      title={`${face.role}. Press, or drag onto the canvas`}
      onClick={() => onPick(face.id)}
      onDragStart={({ dataTransfer }) => dataTransfer.setData("text/plain", face.id)}
    >
      <Portrait face={face} />
      {face.name}
    </button>
  ));
}

/** Who comes next, asked where a link was let go on nothing. */
export function CrewMenu({ people, onPick, left, top }: CrewProps & { left: number; top: number }) {
  return (
    <div className="crew__menu" role="menu" aria-label="Who comes next" style={{ left, top }}>
      {people.map((face, at) => (
        <button key={face.id} type="button" role="menuitem" autoFocus={at === 0} onClick={() => onPick(face.id)}>
          <Portrait face={face} />
          <b>{face.name}</b>
          <i>{face.role}</i>
        </button>
      ))}
    </div>
  );
}
