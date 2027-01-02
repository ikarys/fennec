import { useState } from "react";
import type { ModelServer, ModelSettings } from "../api/settings-types";
import { Models } from "./Models";
import type { EditModels } from "./Models";
import { ServerForm } from "./ServerForm";
import type { ServerKind } from "./ServerForm";
import { Tick, Ticks } from "./Ticks";
import "./Providers.css";

/** Props for {@link Providers}. */
export interface ProvidersProps {
  servers: ModelServer[];
  /** Well-known ones, to propose. */
  known: ModelSettings["public"];
  onEdit: EditModels;
}

/** Where the models are: at home, or at a provider that wants a key. */
export function Providers({ servers, known, onEdit }: ProvidersProps) {
  const kind: ServerKind = {
    ways: ["nothing", "key", "headers"],
    place: "Address",
    hint: "openrouter.ai/api/v1, or 192.168.1.20:8080",
    known,
  };
  return (
    <>
      <h2>
        Providers <small>Any server that speaks the OpenAI API. A key stays with Fennec: the agent never has it.</small>
      </h2>
      <Ticks>
        {servers.map((server) => (
          // Anew once it gives models, to open on them.
          <Provider key={`${server.url} ${server.models.length > 0}`} server={server} kind={kind} onEdit={onEdit} />
        ))}
      </Ticks>
      <ServerForm label="Add a provider" kind={kind} onSave={(typed) => onEdit({ do: "add", ...typed })} />
    </>
  );
}

/** Props for {@link Provider}. */
interface ProviderProps {
  server: ModelServer;
  kind: ServerKind;
  onEdit: EditModels;
}

/** One provider, which opens on its models. */
function Provider({ server, kind, onEdit }: ProviderProps) {
  const { url, name, standing, trouble, by, kept, fixed, models } = server;
  const title = name || url;
  const [editing, setEditing] = useState(false);
  // One that offers nothing yet waits for its models to be picked. It stays open once the first one is.
  const [open] = useState(models.length > 0 && !models.some((model) => model.offered));
  if (editing) {
    return (
      <li>
        <ServerForm
          label={`Edit ${title}`}
          kind={kind}
          server={{ name, at: url, by, kept }}
          fixed={fixed !== ""}
          onSave={(typed) => onEdit({ do: "change", url, ...typed })}
          onClose={() => setEditing(false)}
        />
      </li>
    );
  }
  return (
    <Tick
      name={title}
      what={<span className={trouble ? "tone--bad" : undefined}>{standing}</span>}
      open={open}
      aside={by !== "nothing" && <span className="providers__key">{by === "headers" ? "Headers kept" : "Key kept"}</span>}
      acts={[
        { icon: "edit", label: `Edit ${title}`, onPress: () => setEditing(true) },
        { icon: "reload", label: `Ask ${title} again for its models`, onPress: () => void onEdit({ do: "look", url }) },
        { icon: "drop", label: `Remove ${title}`, removes: true, held: fixed, onPress: () => void onEdit({ do: "remove", url }) },
      ]}
    >
      <code>{url}</code>
      {fixed !== "" && <p>{fixed}</p>}
      <Models url={url} models={models} onEdit={onEdit} />
    </Tick>
  );
}
