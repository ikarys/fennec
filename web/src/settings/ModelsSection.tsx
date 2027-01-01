import * as api from "../api/settings";
import type { ModelEdit } from "../api/settings-types";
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
  const { servers, public: known, pictures, context, usual_context } = value;
  const edit = (what: ModelEdit): Promise<boolean> => change(() => api.editModels(what));
  return (
    <section aria-label="Models">
      {error !== "" && (
        <p role="alert" className="tone--bad">
          {error}
        </p>
      )}
      <Setting label="Pictures" note="The model that draws when the agent needs a picture.">
        <Choice label="Model of the pictures" picks={pictures} onPick={(id) => edit({ do: "pictures", id })} />
      </Setting>
      <Setting label="Tokens a model holds" note="Only used when its server does not say.">
        <Field
          label="Tokens a model holds"
          value={context === null ? "" : String(context)}
          placeholder={usual_context}
          onSave={(typed) => edit({ do: "context", tokens: tokensOf(typed) })}
        />
      </Setting>
      <Providers servers={servers} known={known} onEdit={edit} />
    </section>
  );
}
