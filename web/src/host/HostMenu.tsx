import { useEffect, useRef, useState } from "react";
import { getHosts, manage } from "../api/client";
import type { Host, Hosts } from "../api/types";
import { openFactory } from "../app/useAddress";
import { Portrait } from "../factory/Portrait";
import { Icon } from "../ui/Icon";
import { Menu } from "../ui/Menu";
import "./HostMenu.css";

/** Props for {@link HostMenu}. */
export interface HostMenuProps {
  /** Who answers now. */
  host: Host;
  onPick: (host: Host) => unknown;
}

/** Who the user talks to: pressed, it offers the others. */
export function HostMenu({ host, onPick }: HostMenuProps) {
  const button = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  return (
    <>
      <button ref={button} type="button" className="host" aria-haspopup="dialog" aria-label={`You talk to ${host.name}`} title={`You talk to ${host.name}: ${host.about}`} onClick={() => setOpen(true)}>
        <Portrait face={host} />
        <span>{host.name}</span>
      </button>
      {open && button.current !== null && (
        <Others
          from={button.current}
          chosen={host.id}
          onClose={() => setOpen(false)}
          onPick={(picked) => {
            setOpen(false);
            void onPick(picked);
          }}
        />
      )}
    </>
  );
}

/** Props for {@link Others}. */
interface OthersProps {
  from: Element;
  chosen: string;
  onPick: (host: Host) => void;
  onClose: () => void;
}

/** Everyone there is. Read each time: the team changes elsewhere. */
function Others({ from, chosen, onPick, onClose }: OthersProps) {
  const [hosts, setHosts] = useState<Hosts | null>(null);
  const [error, setError] = useState("");
  const refuse = (refusal: Error): void => setError(refusal.message);
  useEffect(() => void getHosts(chosen).then(setHosts, refuse), [chosen]);
  const hire = (): void =>
    void manage("agents").then((made) => {
      onClose();
      openFactory(`agent/${made}`);
    }, refuse);
  // It takes its place once, with all its lines.
  if (hosts === null && error === "") return null;
  const line = (host: Host) => (
    <button key={host.id} type="button" aria-current={host.on || undefined} onClick={() => onPick(host)}>
      <Portrait face={host} />
      <span>{host.name}</span>
      <small>{host.about}</small>
    </button>
  );
  return (
    <Menu label="Who you talk to" from={from} start onClose={onClose}>
      <h4>You talk to</h4>
      {hosts?.ready.map(line)}
      <h4>Your team</h4>
      {hosts?.team.map(line)}
      <button type="button" onClick={hire}>
        <Icon name="plus" />
        <span>New agent</span>
        <small>opens its page</small>
      </button>
      {error !== "" && <p role="alert">{error}</p>}
    </Menu>
  );
}
