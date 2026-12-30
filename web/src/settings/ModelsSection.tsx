import * as client from "../api/client";
import * as api from "../api/settings";
import type { ModelEdit } from "../api/settings-types";
import { MindMenus } from "../mind/MindMenus";
import { Choice } from "../ui/Choice";
import { Field } from "../ui/Field";
import { tokensOf } from "./Models";
import { Providers } from "./Providers";
import { Setting } from "./Setting";
import { useSettings } from "./useSettings";

/** Props for {@link ModelsSection}. */
export interface ModelsSectionProps {
  /** The menus of the page may have changed. */
  onChange: () => void;
}

/** Where the models are, which ones are offered, and what their servers do not say. */
export function ModelsSection({ onChange }: ModelsSectionProps) {
  const { value, error, change } = useSettings(api.getModels, onChange);
  if (value === null) return <p>{error || "Asking the model servers"}</p>;
  const { start, apart, servers, public: known, pictures, context, fixed } = value;
  const edit = (what: ModelEdit): Promise<boolean> => change(() => api.editModels(what));
  return (
    <section aria-label="Models">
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
          Follow the last model picked in a session
        </label>
      </Setting>
      <Setting label="Pictures" note={fixed.pictures || "The model that draws when the agent needs a picture."}>
        <Choice label="Model of the pictures" picks={pictures} disabled={fixed.pictures !== ""} onPick={(id) => edit({ do: "pictures", id })} />
      </Setting>
      <Setting label="Tokens a model holds" note={fixed.context || "Only used when its server does not say. Empty to count on the servers."}>
        <Field
          label="Tokens a model holds"
          value={context === null ? "" : String(context)}
          placeholder="Told by the server"
          disabled={fixed.context !== ""}
          onSave={(typed) => edit({ do: "context", tokens: tokensOf(typed) })}
        />
      </Setting>
      <Providers servers={servers} known={known} onEdit={edit} />
    </section>
  );
}
