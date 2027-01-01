import { lazy, Suspense, useState } from "react";
import { doorAddress } from "../api/client";
import type { ModelAgent } from "../api/settings-types";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import type { EditModels } from "./Models";
import { Tick, Ticks } from "./Ticks";
import "./Agents.css";

/** A large part of the page, which is only read by who logs in. */
const TerminalScreen = lazy(() => import("../terminal/TerminalScreen").then((all) => ({ default: all.TerminalScreen })));

/** Props for {@link Agents}. */
export interface AgentsProps {
  agents: ModelAgent[];
  onEdit: EditModels;
}

/** The agents that are programs of their own: whether the user is logged in to them, and their models. */
export function Agents({ agents, onEdit }: AgentsProps) {
  return (
    <>
      <h2>
        With your own plan <small>They work on the copy, as Fennec does. You log in yourself: Fennec never reads that login.</small>
      </h2>
      <Ticks>
        {agents.map((agent) => (
          <Agent key={agent.id} agent={agent} onEdit={onEdit} />
        ))}
      </Ticks>
    </>
  );
}

/** One agent, which opens on its models. */
function Agent({ agent, onEdit }: { agent: ModelAgent; onEdit: EditModels }) {
  const { id, name, standing, login, models } = agent;
  const [door, setDoor] = useState<"in" | "out" | null>(null);
  const look = (): void => void onEdit({ do: "look", url: id });
  const leave = (): void => {
    setDoor(null);
    look();
  };
  return (
    <>
      <Tick
        name={name}
        what={standing}
        aside={
          login === "in" && (
            <Button kind="primary" title={`Log in to ${name}`} onPress={() => setDoor("in")}>
              Log in
            </Button>
          )
        }
        acts={[
          { icon: "reload", label: `Look at ${name} again`, onPress: look },
          ...(login === "out" ? [{ icon: "leave" as const, label: `Log out of ${name}`, onPress: () => setDoor("out") }] : []),
        ]}
      >
        {models.length > 0 && (
          <Ticks>
            {models.map((model) => (
              <Tick
                key={model.id}
                name={model.label}
                what={model.standing}
                on={model.offered}
                label={`Offer ${model.label} in the menus`}
                onTick={() => void onEdit({ do: "offer", url: id, id: model.id, on: !model.offered })}
              >
                <code>{model.id}</code>
              </Tick>
            ))}
          </Ticks>
        )}
      </Tick>
      {door !== null && (
        <Dialog title={door === "in" ? `Log in to ${name}` : `Log out of ${name}`} onClose={leave}>
          <div className="agents__door">
            <Suspense fallback={<p>Opening a terminal</p>}>
              <TerminalScreen address={doorAddress(id, door)} onEnd={leave} />
            </Suspense>
          </div>
          <footer className="dialog__actions">
            <Button kind="quiet" onPress={leave}>
              Close
            </Button>
          </footer>
        </Dialog>
      )}
    </>
  );
}
