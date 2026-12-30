import { useEffect, useRef, useState } from "react";
import type { ChangeEvent, KeyboardEvent } from "react";
import { listFolders } from "../api/client";
import type { Folders } from "../api/types";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Icon } from "../ui/Icon";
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

/** Props for the folder list. */
interface FolderListProps {
  /** Last successful listing, or null while loading or after a failure. */
  folders: Folders | null;
  /** Reading failure message, or null when the last reading succeeded. */
  readError: string | null;
  /** Picks a folder by writing its path and listing it. */
  onPick: (path: string) => void;
}

/** Renders the folder list, its empty state, or the reading error. */
function FolderList({ folders, readError, onPick }: FolderListProps) {
  if (readError !== null) {
    return (
      <>
        <p className="new-request__error">{readError}</p>
        <button type="button" className="new-request__folder" onClick={() => onPick("")}>
          Back to home
        </button>
      </>
    );
  }
  if (folders === null) {
    return null;
  }
  return (
    <>
      {folders.parent !== null ? (
        <button
          type="button"
          className="new-request__folder"
          onClick={() => onPick(folders.parent ?? "")}
        >
          {folders.parent === "" ? "Up to home" : `Up to ${folders.parent}`}
        </button>
      ) : null}
      {folders.folders.length === 0 ? (
        <p className="new-request__empty">
          {folders.exact ? "No folders inside this one." : "No folder starts with this name."}
        </p>
      ) : (
        folders.folders.map((folder) => (
          <button
            key={folder.path}
            type="button"
            className="new-request__folder"
            onClick={() => onPick(folder.path)}
          >
            {folder.name}
          </button>
        ))
      )}
    </>
  );
}

/** Picks the folder a new request works in, then starts it. */
export function NewRequestDialog({ initial, onStart, onClose }: NewRequestDialogProps) {
  const [value, setValue] = useState(initial);
  const [folders, setFolders] = useState<Folders | null>(null);
  const [readError, setReadError] = useState<string | null>(null);
  const [startError, setStartError] = useState<string | null>(null);
  const requestRef = useRef(0);

  const load = (path: string): void => {
    const id = ++requestRef.current;
    void (async () => {
      try {
        const next = await listFolders(path);
        if (requestRef.current !== id) return;
        setFolders(next);
        setReadError(null);
      } catch (error) {
        if (requestRef.current !== id) return;
        setFolders(null);
        setReadError(error instanceof Error ? error.message : String(error));
      }
    })();
  };

  useEffect(() => {
    load(initial);
    return () => {
      requestRef.current += 1;
    };
    // Only on mount: the initial folder is listed once.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const pick = (path: string): void => {
    setValue(path);
    load(path);
  };

  const handleChange = (event: ChangeEvent<HTMLInputElement>): void => {
    const next = event.target.value;
    setValue(next);
    load(next);
  };

  const start = async (): Promise<void> => {
    setStartError(null);
    try {
      await onStart(value.trim());
    } catch (error) {
      setStartError(error instanceof Error ? error.message : String(error));
    }
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLInputElement>): void => {
    if (event.key !== "Enter") return;
    event.preventDefault();
    void start();
  };

  return (
    <Dialog title="New request in a folder" onClose={onClose}>
      <div className="new-request">
        <div className="new-request__field">
          <label className="new-request__label" htmlFor="new-request-folder">
            Folder to work in
          </label>
          <input
            id="new-request-folder"
            className="new-request__input"
            type="text"
            value={value}
            onChange={handleChange}
            onKeyDown={handleKeyDown}
            autoFocus
            autoComplete="off"
            spellCheck={false}
            placeholder="Pick a folder below or type its path"
            aria-describedby="new-request-hint"
          />
        </div>
        <div className="new-request__list" role="group" aria-label="Folders">
          <FolderList folders={folders} readError={readError} onPick={pick} />
        </div>
        <p id="new-request-hint" className="new-request__hint">
          It gets a private copy. Your files change only when you accept. Leave empty to start
          from nothing.
        </p>
        {startError !== null ? (
          <p className="new-request__alert" role="alert">
            {startError}
          </p>
        ) : null}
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
