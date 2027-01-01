import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { listFolders, makeFolder } from "../api/client";
import type { Folders } from "../api/types";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { NameField } from "../ui/NameField";
import { reason } from "../ui/text";
import "./FolderPicker.css";

/** Props for {@link FolderPicker}. */
export interface FolderPickerProps {
  label: string;
  /** The path as it is typed. */
  value: string;
  onChange: (path: string) => void;
  /** Enter was pressed on the path. */
  onEnter: () => void;
  /** Id of the text that explains the field. */
  hint: string;
}

/** Props for {@link Bar}. */
interface BarProps {
  folders: Folders;
  /** What was typed leads nowhere: only the places are left. */
  lost: boolean;
  onPick: (path: string) => void;
  onMade: (made: Folders) => void;
  /** Nothing has the focus any more: the name of a new folder was given, or given up. */
  onLeft: () => void;
}

/** Where one is: the places to start from, the way down, and a button to make a folder there. */
function Bar({ folders, lost, onPick, onMade, onLeft }: BarProps) {
  const [naming, setNaming] = useState(false);
  useEffect(() => {
    if (!naming && document.activeElement === document.body) onLeft();
    // Only when the name goes: what the user clicked on meanwhile keeps the focus.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [naming]);
  return (
    <div className="picker__bar">
      <nav className="picker__places" aria-label="Places">
        {folders.places.map(({ name, path, here }) => (
          <button key={path} type="button" aria-current={(here && !lost) || undefined} onClick={() => onPick(path)}>
            {name}
          </button>
        ))}
      </nav>
      {lost ? null : naming ? (
        <NameField
          label="New folder name"
          initial={folders.unfinished}
          makes
          onName={async (name) => onMade(await makeFolder(folders.path, name))}
          onClose={() => setNaming(false)}
        />
      ) : (
        <nav className="picker__trail" aria-label="Parent folders">
          {folders.trail.map(({ name, path }) => (
            <button key={path} type="button" onClick={() => onPick(path)}>
              {name}
            </button>
          ))}
        </nav>
      )}
      {!lost && (
        <Button kind="icon" title="New folder" onPress={() => setNaming(true)}>
          <Icon name="folderPlus" />
        </Button>
      )}
    </div>
  );
}

/**
 * A folder, typed or looked for. In the list the arrows browse: right goes in, left goes up. Enter picks, and then gives the
 * path from the field.
 */
export function FolderPicker({ label, value, onChange, onEnter, hint }: FolderPickerProps) {
  const [folders, setFolders] = useState<Folders | null>(null);
  const [refusal, setRefusal] = useState("");
  const field = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  /** Only the last listing asked for counts. */
  const asked = useRef(0);
  /** The folder to stand on once the list is there, "" for the first one. `null` when the keyboard is elsewhere. */
  const next = useRef<string | null>(null);

  const load = async (path: string): Promise<void> => {
    const own = ++asked.current;
    try {
      const listed = await listFolders(path);
      if (asked.current !== own) return;
      setFolders(listed);
      setRefusal("");
    } catch (problem) {
      if (asked.current === own) setRefusal(reason(problem));
    }
  };
  useEffect(() => {
    void load(value);
    return () => {
      asked.current += 1;
    };
    // Only the path it opens with: the others are listed as they come.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const rows = (): HTMLElement[] => [...(list.current?.querySelectorAll<HTMLElement>("[data-path]") ?? [])];
  useEffect(() => {
    if (next.current === null) return;
    const found = rows().find((row) => row.dataset["path"] === next.current) ?? rows()[0] ?? list.current;
    next.current = null;
    found?.focus();
  }, [folders]);

  const go = (path: string): void => {
    onChange(path);
    void load(path);
  };
  const pick = (path: string): void => {
    go(path);
    field.current?.focus();
  };
  const made = (folder: Folders): void => {
    asked.current += 1;
    setFolders(folder);
    onChange(folder.path);
  };
  const browse = (event: KeyboardEvent<HTMLElement>): void => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const all = rows();
    const at = all.indexOf(event.target as HTMLElement);
    const walk = (path: string | null | undefined, then: string): void => {
      if (path === null || path === undefined) return;
      next.current = then;
      go(path);
    };
    if (event.key === "ArrowDown") all[Math.min(at + 1, all.length - 1)]?.focus();
    else if (event.key === "ArrowUp") (all[at - 1] ?? field.current)?.focus();
    else if (event.key === "ArrowRight") walk(all[at]?.dataset["path"], "");
    else if (event.key === "ArrowLeft") walk(folders?.parent, folders?.path ?? "");
    else if (event.key === "Enter" && at < 0) onEnter();
    else return;
    event.preventDefault();
  };
  const press = (event: KeyboardEvent<HTMLInputElement>): void => {
    if (event.key === "Enter") onEnter();
    else if (event.key === "ArrowDown") rows()[0]?.focus();
    else return;
    event.preventDefault();
  };

  return (
    <div className="picker">
      <label className="picker__label">
        {label}
        <input
          ref={field}
          className="picker__input"
          type="text"
          value={value}
          onChange={(event) => go(event.target.value)}
          onKeyDown={press}
          autoFocus
          autoComplete="off"
          spellCheck={false}
          placeholder="Pick a folder below or type its path"
          aria-describedby={hint}
        />
      </label>
      <div className="picker__box">
        {folders !== null && (
          <Bar folders={folders} lost={refusal !== ""} onPick={pick} onMade={made} onLeft={() => field.current?.focus()} />
        )}
        <div ref={list} className="picker__list" role="group" aria-label="Folders" tabIndex={-1} onKeyDown={browse}>
          {refusal !== "" ? (
            <>
              <p className="picker__refusal">{refusal}</p>
              {folders === null && (
                <button type="button" className="picker__folder" onClick={() => pick("")}>
                  Back to home
                </button>
              )}
            </>
          ) : (
            folders?.folders.map(({ name, path }) => (
              <button key={path} type="button" className="picker__folder" data-path={path} onClick={() => pick(path)}>
                <Icon name="folder" />
                {name}
              </button>
            ))
          )}
          {refusal === "" && folders?.folders.length === 0 && (
            <p className="picker__empty">{folders.exact ? "No folders inside this one." : "No folder starts with this name."}</p>
          )}
        </div>
      </div>
    </div>
  );
}
