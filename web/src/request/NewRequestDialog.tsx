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
  /** Takes the trimmed folder; rejects with a user-facing message. */
  onUse: (folder: string) => Promise<unknown>;
  /** Closes the dialog without a choice. */
  onClose: () => void;
}

/** Picks the folder a new request works in. */
export function NewRequestDialog({ initial, onUse, onClose }: NewRequestDialogProps) {
  const [folder, setFolder] = useState(initial);
  const [refusal, setRefusal] = useState("");
  const hint = useId();
  const use = async (): Promise<void> => {
    setRefusal("");
    try {
      await onUse(folder.trim());
    } catch (problem) {
      setRefusal(reason(problem));
    }
  };
  return (
    <Dialog title="New request in a folder" onClose={onClose}>
      <div className="new-request">
        <FolderPicker label="Folder to work in" value={folder} onChange={setFolder} onEnter={() => void use()} hint={hint} />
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
          <Button kind="primary" onPress={use}>
            <Icon name="check" />
            Use this folder
          </Button>
          <Button kind="quiet" onPress={onClose}>
            Cancel
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
