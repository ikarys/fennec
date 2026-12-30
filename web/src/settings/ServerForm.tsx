import { useId, useState } from "react";
import type { SubmitEvent } from "react";
import type { ServerWay } from "../api/settings-types";
import type { Pick } from "../api/types";
import { Icon } from "../ui/Icon";
import "./ServerForm.css";

/** What the user reads for each way to open a server. */
const WAYS: Record<ServerWay["by"], string> = {
  nothing: "No key",
  key: "API key",
  headers: "Headers",
  login: "OAuth",
};

/** What is said of a value that is there already. */
const KEPT = "Kept. Type to replace it";

/** What the user typed for a server. */
export interface TypedServer {
  name: string;
  at: string;
  way: ServerWay;
}

/** What a kind of server is set with. */
export interface ServerKind {
  /** What can open one. */
  ways: ServerWay["by"][];
  /** What says where it is. */
  place: string;
  hint: string;
  /** It has to have a name. */
  named?: boolean;
  /** The address and the name of the ones to propose. */
  known?: Pick[];
}

/** How a server is set. It names what is kept, and never says its value. */
export interface ServerSet {
  name: string;
  at: string;
  by: ServerWay["by"];
  kept: string[];
  client?: string;
  has_secret?: boolean;
  scopes?: string;
}

/** Props for {@link ServerForm}. */
export interface ServerFormProps {
  /** What it does, for who does not see it. */
  label: string;
  kind: ServerKind;
  /** The server to change. Without one, it adds one. */
  server?: ServerSet;
  /** It stays where it is. */
  fixed?: boolean;
  /** Gives whether it was accepted. */
  onSave: (typed: TypedServer) => Promise<boolean>;
  onClose?: () => void;
}

/** Sets a server: where it is, and what opens it. */
export function ServerForm({ label, kind, server, fixed, onSave, onClose }: ServerFormProps) {
  const { ways, place, hint, named, known } = kind;
  const proposed = useId();
  const [by, setBy] = useState<ServerWay["by"]>(server?.by ?? "nothing");
  const [asking, setAsking] = useState(false);
  const save = async (event: SubmitEvent<HTMLFormElement>): Promise<void> => {
    event.preventDefault();
    const fields = event.currentTarget;
    const typed = new FormData(fields);
    setAsking(true);
    const saved = await onSave({ name: text(typed, "name"), at: text(typed, "at"), way: wayOf(by, typed) });
    setAsking(false);
    // What was refused stays, to be corrected.
    if (!saved) return;
    fields.reset();
    setBy("nothing");
    onClose?.();
  };
  return (
    <form className="server-form" aria-label={label} onSubmit={(event) => void save(event)}>
      <input name="name" aria-label="Name" placeholder={named ? "Name" : "Name, optional"} defaultValue={server?.name} required={named} autoComplete="off" />
      <input name="at" aria-label={place} placeholder={hint} defaultValue={server?.at} readOnly={fixed} required list={known && proposed} autoComplete="off" />
      {known && (
        <datalist id={proposed}>
          {known.map(({ value, label }) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </datalist>
      )}
      <select aria-label="Opened with" value={by} onChange={(event) => setBy(event.target.value as ServerWay["by"])}>
        {ways.map((way) => (
          <option key={way} value={way}>
            {WAYS[way]}
          </option>
        ))}
      </select>
      <div className="server-form__acts">
        <button type="submit" className="button button--plain" disabled={asking}>
          {asking ? "Asking it" : server === undefined ? "Add" : "Save"}
        </button>
        {onClose !== undefined && (
          <button type="button" className="button button--quiet" onClick={onClose}>
            Cancel
          </button>
        )}
      </div>
      {by === "nothing" && server !== undefined && server.kept.length > 0 && server.by === "nothing" && (
        <p>
          Kept: {server.kept.join(", ")}. Write NAME=value before the command to replace one, NAME= to remove it.
        </p>
      )}
      {by === "key" && <Secret name="key" label="API key" kept={server?.by === "key"} />}
      {by === "headers" && <HeaderLines kept={server?.by === "nothing" ? [] : (server?.kept ?? [])} />}
      {by === "login" && (
        <>
          <p>Nothing to give: Connect opens the login page of the server. Only fill this for one that wants a client ID made by you.</p>
          <input name="client" aria-label="Client ID" placeholder="Client ID, optional" defaultValue={server?.client} autoComplete="off" />
          <Secret name="secret" label="Client secret, optional" kept={server?.has_secret === true} />
          <input name="scopes" aria-label="Scopes" placeholder="Scopes, optional" defaultValue={server?.scopes} autoComplete="off" />
        </>
      )}
    </form>
  );
}

/** A value that is never shown. */
function Secret({ name, label, kept }: { name: string; label: string; kept: boolean }) {
  return <input name={name} type="password" aria-label={label} placeholder={kept ? KEPT : label} autoComplete="new-password" />;
}

/** The headers, as many as wanted. */
function HeaderLines({ kept }: { kept: string[] }) {
  const [lines, setLines] = useState(() => (kept.length > 0 ? kept : [""]).map((name, id) => ({ id, name })));
  const more = (): void => setLines([...lines, { id: Math.max(-1, ...lines.map((line) => line.id)) + 1, name: "" }]);
  return (
    <div className="server-form__headers">
      {lines.map(({ id, name }) => (
        <div key={id}>
          <input name="header" aria-label="Header" placeholder="X-Api-Key" defaultValue={name} autoComplete="off" />
          <Secret name="value" label="Value" kept={name !== ""} />
          <button type="button" className="act act--removes" title="Remove this header" aria-label="Remove this header" onClick={() => setLines(lines.filter((line) => line.id !== id))}>
            <Icon name="drop" />
          </button>
        </div>
      ))}
      <button type="button" className="button button--quiet" onClick={more}>
        <Icon name="plus" />
        Header
      </button>
    </div>
  );
}

const text = (typed: FormData, name: string): string => String(typed.get(name) ?? "");

/** What was typed about what opens it. */
function wayOf(by: ServerWay["by"], typed: FormData): ServerWay {
  switch (by) {
    case "nothing":
      return { by };
    case "key":
      return { by, key: text(typed, "key") };
    case "headers": {
      const values = typed.getAll("value");
      return { by, headers: typed.getAll("header").map((name, at) => ({ name: String(name), value: String(values[at]) })) };
    }
    case "login":
      return { by, client: text(typed, "client"), secret: text(typed, "secret"), scopes: text(typed, "scopes") };
  }
}
