import { useEffect, useState } from "react";
import { getLaunch, manage } from "../api/client";
import type { Launch, Way } from "../api/types";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import { Menu } from "../ui/Menu";

/** Props for {@link LaunchMenu}. */
export interface LaunchMenuProps {
  from: Element;
  /** Hands the work over to this workflow, "" for the agent of the session alone. */
  onPick: (flow: string) => void;
  onClose: () => void;
}

/** Who does the work once the user has left: the agent of the session, or a team that follows a workflow. */
export function LaunchMenu({ from, onPick, onClose }: LaunchMenuProps) {
  const [launch, setLaunch] = useState<Launch | null>(null);
  const [error, setError] = useState("");
  /** Reads the list again, after `first` when it is given. */
  const read = async (first?: () => Promise<unknown>): Promise<void> => {
    try {
      await first?.();
      setLaunch(await getLaunch());
      setError("");
    } catch (refusal) {
      setError((refusal as Error).message);
    }
  };
  useEffect(() => void read(), []);
  // It takes its place once, with all its lines.
  if (launch === null && error === "") return null;
  const { flows, ready } = launch ?? { flows: [], ready: [] };
  return (
    <Menu label="I leave you to it" from={from} onClose={onClose}>
      <h4>I leave you to it</h4>
      <button type="button" onClick={() => onPick("")}>
        <Icon name="coffee" />
        <span>On its own</span>
        <small>one agent</small>
      </button>
      <Ways title="With your team" icon="workflow" ways={flows} onPick={onPick} />
      <Ways title="Add a ready one" icon="plus" ways={ready} onPick={(id) => void read(() => manage("ready", { id }))} />
      {error !== "" && <p role="alert">{error}</p>}
    </Menu>
  );
}

/** Props for {@link Ways}. */
interface WaysProps {
  title: string;
  icon: IconName;
  ways: Way[];
  onPick: (id: string) => void;
}

/** Some workflows, under what pressing one does. */
function Ways({ title, icon, ways, onPick }: WaysProps) {
  if (ways.length === 0) return null;
  return (
    <>
      <h4>{title}</h4>
      {ways.map(({ id, name, about }) => (
        <button key={id} type="button" onClick={() => onPick(id)}>
          <Icon name={icon} />
          <span>{name}</span>
          <small>{about}</small>
        </button>
      ))}
    </>
  );
}
