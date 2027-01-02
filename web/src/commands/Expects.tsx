import { useState } from "react";
import type { ExpectedCommand } from "../api/types";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import "./Expects.css";
import "./prompt.css";

/** Props for {@link Expects}. */
export interface ExpectsProps {
  command: ExpectedCommand;
}

/** What the command that is being written expects, and what it says on demand. */
export function Expects({ command: { usage, what, path, text } }: ExpectsProps) {
  const [reading, setReading] = useState(false);
  const close = (): void => setReading(false);
  return (
    <div className="expects">
      <code>{usage}</code>
      <span title={what}>{what}</span>
      {path !== "" && (
        <button type="button" onClick={() => setReading(true)}>
          See what it says
        </button>
      )}
      {reading && (
        <Dialog title={usage} onClose={close}>
          <p className="expects__path">{path}</p>
          <pre className="prompt">{text}</pre>
          <div className="dialog__actions">
            <Button kind="plain" onPress={close}>
              Close
            </Button>
          </div>
        </Dialog>
      )}
    </div>
  );
}
