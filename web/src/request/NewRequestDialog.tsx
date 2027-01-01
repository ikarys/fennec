import { useId, useState } from "react";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Icon } from "../ui/Icon";
import { reason } from "../ui/text";
import { FolderPicker } from "./FolderPicker";
import "./NewRequestDialog.css";

/** Props for the dialog that picks the folder a new request works in. */
export interface NewRequestDialogProps {
  /** Folder shown first, usually the last one used. */
  initial: string;
  /** Starts a request in the trimmed folder; rejects with a user-facing message. */
  onStart: (folder: string) => Promise<unknown>;
  /** Closes the dialog without starting. */
  onClose: () => void;
}

/** Picks the folder a new request works in, then starts it. */
export function NewRequestDialog({ initial, onStart, onClose }: NewRequestDialogProps) {
  const [folder, setFolder] = useState(initial);
  const [refusal, setRefusal] = useState("");
  const hint = useId();
  const start = async (): Promise<void> => {
    setRefusal("");
    try {
      await onStart(folder.trim());
    } catch (problem) {
      setRefusal(reason(problem));
    }
  };
  return (
    <Dialog title="New request in a folder" onClose={onClose}>
      <div className="new-request">
        <FolderPicker label="Folder to work in" value={folder} onChange={setFolder} onEnter={() => void start()} hint={hint} />
        <p id={hint} className="new-request__hint">
          It gets a private copy. Your files change only when you accept. Leave empty to start
          from nothing.
        </p>
        {refusal !== "" && (
          <p className="new-request__alert" role="alert">
            {refusal}
          </p>
        )}
        <div className="new-request__actions">
          <Button kind="primary" onPress={start}>
            <Icon name="play" />
            Start
          </Button>
          <Button kind="quiet" onPress={onClose}>
            Cancel
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
