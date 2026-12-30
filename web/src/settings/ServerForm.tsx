import { useState } from "react";
import type { SubmitEvent } from "react";
import type { McpServer, McpWay } from "../api/settings-types";
import { Icon } from "../ui/Icon";
import "./ServerForm.css";

/** What the user reads for each way to open a server. */
const WAYS: Record<McpWay["by"], string> = {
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
  way: McpWay;
}

/** Props for {@link ServerForm}. */
export interface ServerFormProps {
  /** What it does, for who does not see it. */
  label: string;
  /** The server to change. Without one, it adds one. */
  server?: McpServer;
  /** Gives whether it was accepted. */
  onSave: (typed: TypedServer) => Promise<boolean>;
  onClose?: () => void;
}

/** Sets an MCP server: its address or its command, and what opens it. */
export function ServerForm({ label, server, onSave, onClose }: ServerFormProps) {
  const form = server?.form;
  const [by, setBy] = useState<McpWay["by"]>(form?.by ?? "nothing");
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
      <input name="name" aria-label="Name" placeholder="Name" defaultValue={server?.name} required autoComplete="off" />
      <input name="at" aria-label="Address or command" placeholder="https://box/mcp, or KEY=abc npx some-server" defaultValue={form?.at} required autoComplete="off" />
      <select aria-label="Opened with" value={by} onChange={(event) => setBy(event.target.value as McpWay["by"])}>
        {Object.entries(WAYS).map(([way, name]) => (
          <option key={way} value={way}>
            {name}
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
      {by === "nothing" && form !== undefined && form.kept.length > 0 && form.by === "nothing" && (
        <p>
          Kept: {form.kept.join(", ")}. Write NAME=value before the command to replace one, NAME= to remove it.
        </p>
      )}
      {by === "key" && <Secret name="key" label="API key" kept={form?.by === "key"} />}
      {by === "headers" && <HeaderLines kept={form?.by === "nothing" ? [] : (form?.kept ?? [])} />}
      {by === "login" && (
        <>
          <p>Nothing to give: Connect opens the login page of the server. Only fill this for one that wants a client ID made by you.</p>
          <input name="client" aria-label="Client ID" placeholder="Client ID, optional" defaultValue={form?.client} autoComplete="off" />
          <Secret name="secret" label="Client secret, optional" kept={form?.has_secret === true} />
          <input name="scopes" aria-label="Scopes" placeholder="Scopes, optional" defaultValue={form?.scopes} autoComplete="off" />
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
function wayOf(by: McpWay["by"], typed: FormData): McpWay {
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
