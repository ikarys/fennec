import { useState } from "react";
import type { ReactNode } from "react";
import type { Recipe } from "../api/types";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Icon } from "../ui/Icon";
import { reason } from "../ui/text";
import "./ServerDialog.css";

/** Props for {@link ServerDialog}. */
export interface ServerDialogProps {
  initial: Recipe;
  /** Keeps it, and starts it when asked. A refusal is thrown, and shown here. */
  onSave: (order: Recipe & { start: boolean }) => Promise<unknown>;
  /** Stops it and forgets it. Absent for a new one. */
  onRemove?: () => Promise<unknown>;
  onClose: () => void;
}

/** How a server starts. */
export function ServerDialog({ initial, onSave, onRemove, onClose }: ServerDialogProps) {
  const [name, setName] = useState(initial.name);
  const [command, setCommand] = useState(initial.command);
  const [inside, setInside] = useState(initial.inside);
  const [port, setPort] = useState(initial.port === null ? "" : String(initial.port));
  const [refusal, setRefusal] = useState("");
  const attempt = async (what: () => Promise<unknown>): Promise<void> => {
    setRefusal("");
    try {
      await what();
      onClose();
    } catch (problem) {
      setRefusal(reason(problem));
    }
  };
  const save = (start: boolean) => (): Promise<void> =>
    attempt(() => onSave({ name, command, inside, port: port === "" ? null : Number(port), start }));
  return (
    <Dialog title={onRemove === undefined ? "New server" : initial.name} onClose={onClose}>
      <form
        className="recipe"
        onSubmit={(event) => {
          event.preventDefault();
          void save(true)();
        }}
      >
        <Line label="Name">
          <input value={name} placeholder="site" autoComplete="off" autoFocus onChange={(event) => setName(event.target.value)} />
        </Line>
        <Line label="Command">
          <input className="recipe__code" value={command} placeholder="npm run dev" autoComplete="off" spellCheck={false} onChange={(event) => setCommand(event.target.value)} />
        </Line>
        <Line label="Folder">
          <input className="recipe__code" value={inside} placeholder="the one of the project" autoComplete="off" spellCheck={false} onChange={(event) => setInside(event.target.value)} />
        </Line>
        <Line label="Port">
          <input type="number" min={1} max={65535} value={port} placeholder="read in what it prints" onChange={(event) => setPort(event.target.value)} />
        </Line>
        <p className="recipe__hint">It runs on your machine, with your rights, until you stop it or Fennec ends. A port is given to it as PORT.</p>
        {refusal !== "" && <p role="alert">{refusal}</p>}
        {/* Enter presses it. */}
        <button type="submit" hidden />
      </form>
      <div className="dialog__actions">
        <Button kind="primary" onPress={save(true)}>
          <Icon name="play" />
          Save and start
        </Button>
        <Button kind="plain" onPress={save(false)}>
          Save
        </Button>
        {onRemove !== undefined && (
          <Button kind="danger" onPress={() => attempt(onRemove)}>
            <Icon name="drop" />
            Remove
          </Button>
        )}
        <Button kind="quiet" onPress={onClose}>
          Cancel
        </Button>
      </div>
    </Dialog>
  );
}

/** One line of the form. */
function Line({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label>
      <span>{label}</span>
      {children}
    </label>
  );
}
