import { useEffect, useRef, useState } from "react";
import { act, getOffers } from "../api/client";
import type { Item, Recipe, Server } from "../api/types";
import { Acts } from "../ui/Acts";
import type { Act } from "../ui/Acts";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Menu } from "../ui/Menu";
import { serverActs } from "./acts";
import { ServerDialog } from "./ServerDialog";
import { Where } from "./Where";
import "./ServersButton.css";

/** A server to write: a new one has no number. */
type Draft = Recipe & { id?: number };

const BLANK: Draft = { name: "", command: "", inside: "", port: null };

/** Props for {@link ServersButton}. */
export interface ServersButtonProps {
  /** The session it is in. */
  id: string;
  servers: NonNullable<Item["servers"]>;
  /** Does something with a server. */
  onOrder: (order: object) => Promise<unknown>;
  /** Shows what a server prints. */
  onOutput: (server: number) => void;
}

/** The servers of the project: pressed, it lists them, and what its files can start. */
export function ServersButton({ id, servers, onOrder, onOutput }: ServersButtonProps) {
  const button = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<Draft | null>(null);
  const write = (one: Draft): void => {
    setOpen(false);
    setDraft(one);
  };
  return (
    <>
      <span ref={button} className={`servers tone--${servers.tone}`} data-tone={servers.tone}>
        <Button kind="icon" title="Servers" onPress={() => setOpen(true)}>
          <Icon name="play" />
        </Button>
      </span>
      {open && button.current !== null && (
        <ServersMenu
          id={id}
          from={button.current}
          list={servers.list}
          onOrder={onOrder}
          onOutput={(server) => {
            setOpen(false);
            onOutput(server);
          }}
          onWrite={write}
          onClose={() => setOpen(false)}
        />
      )}
      {draft !== null && (
        <ServerDialog
          initial={draft}
          onSave={(order) => act(id, "servers", { do: "write", id: draft.id, ...order })}
          onRemove={draft.id === undefined ? undefined : () => act(id, "servers", { do: "remove", id: draft.id })}
          onClose={() => setDraft(null)}
        />
      )}
    </>
  );
}

/** Props for {@link ServersMenu}. */
interface ServersMenuProps {
  id: string;
  from: Element;
  list: Server[];
  onOrder: ServersButtonProps["onOrder"];
  onOutput: (server: number) => void;
  onWrite: (draft: Draft) => void;
  onClose: () => void;
}

/** One line by server, then one by server its files can start. */
function ServersMenu({ id, from, list, onOrder, onOutput, onWrite, onClose }: ServersMenuProps) {
  const [offers, setOffers] = useState<Recipe[] | null>(null);
  // One that is added is offered no more.
  useEffect(() => void getOffers(id).then(setOffers, () => setOffers([])), [id, list.length]);
  // It takes its place once, with all its lines.
  if (offers === null) return null;
  const acts = (server: Server): Act[] => [
    ...serverActs(server, onOrder),
    ...(server.round > 0 ? [{ icon: "log", label: "Output", onPress: () => onOutput(server.id) } as const] : []),
    { icon: "edit", label: "Change", onPress: () => onWrite(server) },
  ];
  return (
    <Menu label="Servers" from={from} onClose={onClose}>
      {list.map((server) => (
        <div key={server.id} className="servers__line" role="group" aria-label={server.name}>
          <i className={`servers__dot tone--${server.tone}`} data-tone={server.tone} />
          <b>{server.name}</b>
          <Where server={server} />
          <span className="servers__acts">
            <Acts acts={acts(server)} />
          </span>
        </div>
      ))}
      {offers.length > 0 && <h4>Found in your files</h4>}
      {offers.map((offer) => (
        <div key={offer.name} className="servers__line" role="group" aria-label={offer.name}>
          <i className="servers__dot" />
          <b>{offer.name}</b>
          <code title={offer.command}>{offer.command}</code>
          <span className="servers__acts">
            <Acts
              acts={[
                { icon: "play", label: "Add and start", onPress: () => void onOrder({ do: "write", ...offer, start: true }) },
                { icon: "edit", label: "Change first", onPress: () => onWrite(offer) },
              ]}
            />
          </span>
        </div>
      ))}
      <button type="button" onClick={() => onWrite(BLANK)}>
        <Icon name="plus" />
        <span>New server</span>
      </button>
    </Menu>
  );
}
