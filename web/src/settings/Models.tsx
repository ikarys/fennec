import { useState } from "react";
import type { ModelEdit, ServedModel } from "../api/settings-types";
import { Field } from "../ui/Field";
import { Setting } from "./Setting";
import { Tick, Ticks } from "./Ticks";

/** Beyond that many models, only the ones in the menus are shown, and the ones looked for. */
const LONG = 20;

/** The most that are shown of the ones looked for. */
const MOST = 50;

/** Makes one change. Gives whether it was accepted. */
export type EditModels = (edit: ModelEdit) => Promise<boolean>;

/** Props for {@link Models}. */
export interface ModelsProps {
  /** Their provider. */
  url: string;
  models: ServedModel[];
  onEdit: EditModels;
}

/** The models of a provider: which ones are in the menus, and what is said of them. */
export function Models({ url, models, onEdit }: ModelsProps) {
  const [sought, setSought] = useState("");
  const long = models.length > LONG;
  const found = models.filter((model) => (sought === "" ? !long || model.offered : matches(model, sought)));
  return (
    <div className="models">
      {long && (
        <input
          type="search"
          className="field"
          aria-label="Find a model"
          placeholder={`Find one of the ${models.length} models`}
          value={sought}
          onChange={(event) => setSought(event.target.value)}
        />
      )}
      <Ticks>
        {found.slice(0, MOST).map((model) => (
          <Model key={model.id} url={url} model={model} onEdit={onEdit} />
        ))}
      </Ticks>
      {found.length > MOST && <p>{found.length - MOST} more: say more of the name.</p>}
      {sought !== "" && found.length === 0 && <p>No model has this in its name.</p>}
      <Field
        label="Add a model by hand"
        value=""
        placeholder="Add by hand: the id of a model"
        onSave={(id) => onEdit({ do: "add_model", url, id, label: "", tokens: null })}
      />
    </div>
  );
}

/** One model, which opens on what the user can say of it. */
function Model({ url, model, onEdit }: { url: string; model: ServedModel; onEdit: EditModels }) {
  const { id, label, standing, offered, added, named, tokens, holds } = model;
  const say = (said: { label?: string; tokens?: number | null }): Promise<boolean> =>
    onEdit({ do: "set_model", url, id, label: named, tokens, ...said });
  return (
    <Tick
      name={label}
      what={standing}
      on={offered}
      label={`Offer ${label} in the menus`}
      onTick={() => void onEdit({ do: "offer", url, id, on: !offered })}
      acts={added ? [{ icon: "drop", label: `Remove ${label}`, removes: true, onPress: () => void onEdit({ do: "drop_model", url, id }) }] : []}
    >
      <code>{id}</code>
      <Setting label="Name">
        <Field label={`Name of ${id}`} value={named} placeholder={label} onSave={(typed) => say({ label: typed })} />
      </Setting>
      <Setting label="Tokens it holds">
        <Field
          label={`Tokens ${id} holds`}
          value={tokens === null ? "" : String(tokens)}
          placeholder={holds === null ? "Not told by its server" : String(holds)}
          onSave={(typed) => say({ tokens: tokensOf(typed) })}
        />
      </Setting>
    </Tick>
  );
}

const matches = ({ id, label }: ServedModel, sought: string): boolean => `${label} ${id}`.toLowerCase().includes(sought.trim().toLowerCase());

/** A typed number of tokens. Empty counts on the server, and what is not a number is refused by Fennec. */
export const tokensOf = (typed: string): number | null => (typed.trim() === "" ? null : Number(typed) || 0);
