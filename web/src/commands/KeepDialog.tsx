import { useId, useState } from "react";
import type { NewCommand } from "../api/types";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import "./KeepDialog.css";

/** What keeping a request as a command takes. */
export interface Keeping {
  /** The session has a folder. */
  project: boolean;
  /** Saves it and gives the name it is called by. A refusal is thrown, with a message made to be shown. */
  save: (command: NewCommand) => Promise<string>;
}

/** Props for {@link KeepDialog}. */
export interface KeepDialogProps {
  /** The request to start from. */
  text: string;
  project: Keeping["project"];
  onSave: Keeping["save"];
  /** Takes the dialog away. */
  onClose: () => void;
}

/** Turns a request into a command the user calls later by typing its name. */
export function KeepDialog({ text, project, onSave, onClose }: KeepDialogProps) {
  const id = useId();
  const [name, setName] = useState("");
  const [what, setWhat] = useState("");
  const [prompt, setPrompt] = useState(() => `${text}\n\n$ARGUMENTS`);
  const [scope, setScope] = useState<"project" | "user">(() => (project ? "project" : "user"));
  const [error, setError] = useState("");
  const [saved, setSaved] = useState("");
  const nameId = `${id}-name`;
  const whatId = `${id}-what`;
  const promptId = `${id}-prompt`;
  const projectId = `${id}-project`;
  const userId = `${id}-user`;
  const groupName = `${id}-scope`;

  const disabled = name.trim() === "" || prompt.trim() === "";
  /** The name as shown in the file, or "name" while it is empty. */
  const shownName = name.trim() === "" ? "name" : name.trim();
  const path = scope === "project" ? `.claude/commands/${shownName}.md` : `~/.claude/commands/${shownName}.md`;

  /** Sends the four values, trimmed, and keeps what was typed if it is refused. */
  const save = async (): Promise<void> => {
    if (disabled) return;
    try {
      const called = await onSave({ name: name.trim(), what: what.trim(), text: prompt.trim(), scope });
      setError("");
      setSaved(called);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Could not save it.");
    }
  };

  const enterSaves = (event: { key: string }): void => {
    if (event.key === "Enter" && !disabled) void save();
  };

  return (
    <Dialog title="Make it a command" onClose={onClose}>
      {saved === "" ? (
        <>
          <div className="keep-dialog">
            <label htmlFor={nameId} className="keep-dialog__label">
              Name
            </label>
            <input
              id={nameId}
              className="keep-dialog__input"
              type="text"
              autoFocus
              placeholder="review-page"
              autoComplete="off"
              spellCheck={false}
              value={name}
              onChange={(event) => setName(event.target.value)}
              onKeyDown={enterSaves}
            />
            <label htmlFor={whatId} className="keep-dialog__label">
              What it does
            </label>
            <input
              id={whatId}
              className="keep-dialog__input"
              type="text"
              placeholder="Shown in the list"
              value={what}
              onChange={(event) => setWhat(event.target.value)}
              onKeyDown={enterSaves}
            />
            <label htmlFor={promptId} className="keep-dialog__label">
              Prompt
            </label>
            <div className="keep-dialog__prompt">
              <textarea
                id={promptId}
                className="keep-dialog__textarea"
                value={prompt}
                onChange={(event) => setPrompt(event.target.value)}
              />
              <p className="keep-dialog__hint">$ARGUMENTS is where the words written after the name go.</p>
            </div>
            {project && (
              <>
                <span className="keep-dialog__label">For</span>
                <div className="keep-dialog__choice" role="radiogroup" aria-label="For">
                  <label htmlFor={projectId} className="keep-dialog__radio">
                    <input
                      id={projectId}
                      type="radio"
                      name={groupName}
                      value="project"
                      checked={scope === "project"}
                      onChange={() => setScope("project")}
                    />
                    This project
                  </label>
                  <label htmlFor={userId} className="keep-dialog__radio">
                    <input
                      id={userId}
                      type="radio"
                      name={groupName}
                      value="user"
                      checked={scope === "user"}
                      onChange={() => setScope("user")}
                    />
                    All my projects
                  </label>
                </div>
              </>
            )}
            <p className="keep-dialog__path">{path}</p>
          </div>
          {error !== "" && (
            <p role="alert" className="keep-dialog__error">
              {error}
            </p>
          )}
          <div className="dialog__actions">
            <Button kind="primary" onPress={save} disabled={disabled}>
              Save
            </Button>
            <Button kind="quiet" onPress={onClose}>
              Cancel
            </Button>
          </div>
        </>
      ) : (
        <div className="keep-dialog__done">
          <p>
            Saved. Type <code>{saved}</code> to use it.
          </p>
          <div className="dialog__actions">
            <Button kind="primary" onPress={onClose}>
              Close
            </Button>
          </div>
        </div>
      )}
    </Dialog>
  );
}
