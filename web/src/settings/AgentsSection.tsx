import * as client from "../api/client";
import * as api from "../api/settings";
import type { ModelEdit } from "../api/settings-types";
import { MindMenus } from "../mind/MindMenus";
import { Agents } from "./Agents";
import { Setting } from "./Setting";
import { useSettings } from "./useSettings";

/** Props for {@link AgentsSection}. */
export interface AgentsSectionProps {
  /** The menus of the page may have changed. */
  onChange: () => void;
}

/** Who works: the agent new sessions start with, and the ones the user logs in to. */
export function AgentsSection({ onChange }: AgentsSectionProps) {
  const { value, error, change } = useSettings(api.getModels, onChange);
  if (value === null) return <p>{error || "Looking for the agents"}</p>;
  const { start, apart, refine, agents } = value;
  const edit = (what: ModelEdit): Promise<boolean> => change(() => api.editModels(what));
  return (
    <section aria-label="Agents">
      {error !== "" && (
        <p role="alert" className="tone--bad">
          {error}
        </p>
      )}
      <Setting label="New sessions" note={start.note || undefined}>
        {/* Two requests: the choice is the one of the line for a new request, the settings are read after it. */}
        <MindMenus brain={start} onChange={(mind) => change(() => client.think(mind).then(api.getModels))} />
        <label>
          <input type="checkbox" checked={!apart} onChange={() => void edit({ do: "apart", apart: !apart })} />
          Follow the last choice made in a session
        </label>
      </Setting>
      <Setting
        label="Refine a task"
        note={refine.note || "It reads the project and writes what the agent needs. A small model costs less, and a better one finds more."}
      >
        <MindMenus brain={refine} onChange={(mind) => edit({ do: "refine", ...mind })} />
      </Setting>
      <Agents agents={agents} onEdit={edit} />
    </section>
  );
}
