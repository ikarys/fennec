import { useState } from "react";
import type { Pile, Target } from "../api/factory-types";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Menu } from "../ui/Menu";
import { Portrait } from "./Portrait";

/** Props for {@link TakersMenu}. */
export interface TakersMenuProps {
  to: Target[];
  /** The column changed, or `null` for a new one. */
  pile: Pile | null;
  from: Element;
  onSave: (ids: string[]) => void;
  onRemove: () => void;
  onClose: () => void;
}

/** Who takes what is dropped in a column: ticked agents and workflows, in the order of the list. */
export function TakersMenu({ to, pile, from, onSave, onRemove, onClose }: TakersMenuProps) {
  const [picked, setPicked] = useState<ReadonlySet<string>>(() => new Set(pile?.picks ?? []));
  const toggle = (id: string): void => {
    setPicked((now) => {
      const next = new Set(now);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };
  const agents = to.filter((one) => one.kind === "agent");
  const flows = to.filter((one) => one.kind === "flow");
  const ids = to
    .filter((one) => (one.kind === "agent" || one.kind === "flow") && picked.has(one.id))
    .map((one) => one.id);
  return (
    <Menu label="Who takes what is dropped here" from={from} onClose={onClose}>
      <p>Whoever is ticked takes what is dropped here. Several: the first one free.</p>
      {agents.length > 0 && (
        <>
          <h4>Team</h4>
          {agents.map((one) => (
            <label key={one.id}>
              <input type="checkbox" checked={picked.has(one.id)} onChange={() => toggle(one.id)} />
              {one.face && <Portrait face={one.face} />}
              <span>{one.label}</span>
              {one.about !== "" && <small>{one.about}</small>}
            </label>
          ))}
        </>
      )}
      {flows.length > 0 && (
        <>
          <h4>Workflows</h4>
          {flows.map((one) => (
            <label key={one.id}>
              <input type="checkbox" checked={picked.has(one.id)} onChange={() => toggle(one.id)} />
              <Icon name="workflow" />
              <span>{one.label}</span>
              {one.about !== "" && <small>{one.about}</small>}
            </label>
          ))}
        </>
      )}
      <footer>
        {pile && (
          <Button kind="danger" onPress={onRemove}>
            <Icon name="drop" />
            Remove the column
          </Button>
        )}
        <Button kind="primary" disabled={picked.size === 0} onPress={() => onSave(ids)}>
          {pile ? "Keep" : "Add"}
        </Button>
      </footer>
    </Menu>
  );
}
