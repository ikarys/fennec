import { useId, useRef, useState } from "react";
import { makeFolder } from "../api/client";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Icon } from "../ui/Icon";
import { reason } from "../ui/text";
import { FolderPicker } from "./FolderPicker";
import "./NewProjectDialog.css";

/** Props for the dialog that makes a new project folder and starts there. */
export interface NewProjectDialogProps {
  /** Parent shown first, usually the last folder used. */
  initial: string;
  /** Takes the path of the folder just made; rejects with a user-facing message. */
  onUse: (folder: string) => Promise<unknown>;
  /** Closes the dialog without making anything. */
  onClose: () => void;
}

/** Makes a new folder inside a parent, then starts a request in it. */
export function NewProjectDialog({ initial, onUse, onClose }: NewProjectDialogProps) {
  const [parent, setParent] = useState(initial);
  const [name, setName] = useState("");
  const [refusal, setRefusal] = useState("");
  const hint = useId();
  const nameField = useRef<HTMLInputElement>(null);

  const create = async (): Promise<void> => {
    const wanted = name.trim();
    if (wanted === "") {
      setRefusal("Give it a name");
      nameField.current?.focus();
      return;
    }
    setRefusal("");
    try {
      const made = await makeFolder(parent.trim(), wanted);
      await onUse(made.path);
    } catch (problem) {
      setRefusal(reason(problem));
      nameField.current?.focus();
    }
  };

  return (
    <Dialog title="New project" onClose={onClose}>
      <div className="new-project">
        <FolderPicker
          label="Parent folder"
          value={parent}
          onChange={setParent}
          onEnter={() => nameField.current?.focus()}
          hint={hint}
        />
        <label className="new-project__name">
          Project name
          <input
            ref={nameField}
            type="text"
            autoComplete="off"
            spellCheck={false}
            placeholder="Project name"
            aria-label="Project name"
            aria-invalid={refusal !== ""}
            value={name}
            onChange={(event) => setName(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                void create();
              }
            }}
          />
        </label>
        <p id={hint} className="new-project__hint">
          It makes a new folder inside the parent, then starts there on a private copy. Your files change only when you
          accept.
        </p>
        {refusal !== "" && (
          <p className="new-project__alert" role="alert">
            {refusal}
          </p>
        )}
        <div className="new-project__actions">
          <Button kind="primary" onPress={create}>
            <Icon name="plus" />
            Create and start
          </Button>
          <Button kind="quiet" onPress={onClose}>
            Cancel
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
