import type { Target } from "../api/factory-types";
import { Icon } from "../ui/Icon";
import { Menu } from "../ui/Menu";
import { Portrait } from "./Portrait";

/** Props for {@link GiveMenu}. */
export interface GiveMenuProps {
  to: Target[];
  from: Element;
  onGive: (id: string) => void;
  onClose: () => void;
}

/** Who takes a task: a session with the user, then the team, then the workflows. */
export function GiveMenu({ to, from, onGive, onClose }: GiveMenuProps) {
  const sessions = to.filter((one) => one.kind === "session");
  const agents = to.filter((one) => one.kind === "agent");
  const flows = to.filter((one) => one.kind === "flow");
  return (
    <Menu label="Give it to" from={from} onClose={onClose}>
      {sessions.map((one) => (
        <button key={one.id} type="button" onClick={() => onGive(one.id)}>
          <Icon name="talk" />
          <span>{one.label}</span>
        </button>
      ))}
      {agents.length > 0 && (
        <>
          <h4>Team</h4>
          {agents.map((one) => (
            <button key={one.id} type="button" onClick={() => onGive(one.id)}>
              {one.face && <Portrait face={one.face} />}
              <span>{one.label}</span>
              {one.about !== "" && <small>{one.about}</small>}
            </button>
          ))}
        </>
      )}
      {flows.length > 0 && (
        <>
          <h4>Workflows</h4>
          {flows.map((one) => (
            <button key={one.id} type="button" onClick={() => onGive(one.id)}>
              <Icon name="workflow" />
              <span>{one.label}</span>
              {one.about !== "" && <small>{one.about}</small>}
            </button>
          ))}
        </>
      )}
    </Menu>
  );
}
