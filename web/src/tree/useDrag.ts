import { useState } from "react";
import type { DragEvent } from "react";

/** What is under the hand: a project, or a session of a project. */
export type Held = { project: string; session: string | null };

/** Where it would land. */
export interface Landing {
  /** The project, and the group for a session, "" for none. */
  project: string;
  group: string;
  /** On which side of a project another one goes. */
  after: boolean;
}

/** What a branch puts on its element to receive things. */
type Zone = Pick<React.DOMAttributes<HTMLElement>, "onDragOver" | "onDrop"> & { "data-over"?: "in" | "before" | "after" };

/** What a line puts on its element to be moved. */
type Handle = Pick<React.DOMAttributes<HTMLElement>, "onDragStart" | "onDragEnd"> & { draggable: true };

/** Moves projects beside each other, and sessions between the groups of their project, with the mouse. */
export function useDrag(onLand: (held: Held, landing: Landing) => void) {
  const [held, setHeld] = useState<Held | null>(null);
  const [over, setOver] = useState<Landing | null>(null);
  const end = (): void => {
    setHeld(null);
    setOver(null);
  };

  /** A session stays in its project, whose folder it works in. A project goes anywhere but on itself. */
  const landing = (event: DragEvent<HTMLElement>, project: string, group: string): Landing | null => {
    if (held === null || (held.session === null) === (held.project === project)) return null;
    const { top, height } = event.currentTarget.getBoundingClientRect();
    return { project, group, after: held.session === null && event.clientY > top + height / 2 };
  };

  const handle = (thing: Held): Handle => ({
    draggable: true,
    onDragStart: (event) => {
      // A line inside a branch that moves too: only the line does.
      event.stopPropagation();
      event.dataTransfer.effectAllowed = "move";
      event.dataTransfer.setData("text/plain", thing.session ?? thing.project);
      setHeld(thing);
    },
    onDragEnd: end,
  });

  const zone = (project: string, group: string): Zone => {
    const here = over !== null && over.project === project && over.group === group;
    const side = over?.after ? "after" : "before";
    return {
      "data-over": here ? (held?.session === null ? side : "in") : undefined,
      onDragOver: (event) => {
        // A project is beside a whole project, never beside a group of it.
        if (held?.session === null && group !== "") return;
        event.stopPropagation();
        const next = landing(event, project, group);
        if (next !== null) event.preventDefault();
        setOver((now) => (JSON.stringify(now) === JSON.stringify(next) ? now : next));
      },
      onDrop: (event) => {
        if (held?.session === null && group !== "") return;
        event.stopPropagation();
        const place = landing(event, project, group);
        if (held === null || place === null) return;
        event.preventDefault();
        onLand(held, place);
        end();
      },
    };
  };
  return { handle, zone };
}
