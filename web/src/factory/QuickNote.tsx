import { useEffect, useId, useState } from "react";
import * as api from "../api/client";
import type { Listing } from "../api/factory-types";
import type { Project } from "../api/types";
import { useAttempt } from "../app/useAttempt";
import { Line } from "../composer/Line";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Icon } from "../ui/Icon";
import "./GiveLine.css";
import "./QuickNote.css";

/** Props for {@link QuickNote}. */
export interface QuickNoteProps {
  shown: boolean;
  /** Where the user is: the note is for there, unless they pick another project. */
  here: Pick<Project, "folder" | "label">;
  onClose: () => void;
}

/** A task written over any screen, for nobody yet. Closing it keeps what was typed for the next time. */
export function QuickNote({ shown, here, onClose }: QuickNoteProps) {
  const id = useId();
  const [text, setText] = useState("");
  const [others, setOthers] = useState<Project[]>([]);
  /** The folder picked, `null` for where the user is. */
  const [picked, setPicked] = useState<string | null>(null);
  const [listing, setListing] = useState<Listing | null>(null);
  const { error, attempt, forget } = useAttempt();

  useEffect(() => {
    if (!shown) return;
    setPicked(null);
    forget();
    void attempt(async () => setOthers((await api.getFactory({})).give.projects));
  }, [shown, attempt, forget]);

  useEffect(() => {
    // One line is one task: there is nothing to ask.
    if (!shown || !text.trim().includes("\n")) {
      setListing(null);
      return;
    }
    let late = false;
    api.splitTasks(text).then(
      (next) => !late && setListing(next),
      () => !late && setListing(null),
    );
    return () => {
      late = true;
    };
  }, [shown, text]);

  if (!shown) return null;
  const project = picked ?? here.folder;
  const list = listing !== null && listing.act !== "" ? listing : null;
  // It is known before the others are read: a note typed fast goes to the right place.
  const projects = others.some((one) => one.folder === here.folder) ? others : [here, ...others];
  const add = async (what: "tasks" | "tasks/each"): Promise<void> => {
    if (text.trim() === "") return;
    if ((await attempt(() => api.manage(what, { project, text }))) === undefined) return;
    setText("");
    onClose();
  };
  return (
    <Dialog title="Quick note" onClose={onClose}>
      <div className="note">
        {error !== "" && (
          <p className="composer__error" role="alert">
            {error}
          </p>
        )}
        <div className="composer__box">
          <Line
            id={id}
            label="Note"
            placeholder="What has to be done? The first line is the title"
            text={text}
            onText={setText}
            onSend={() => void add("tasks")}
          />
        </div>
        {list !== null && (
          <div className="note__list">
            <p>One task for each item, or all of it in one:</p>
            <ul>
              {list.titles.map((title, at) => (
                <li key={at}>{title}</li>
              ))}
            </ul>
            {list.left !== "" && <p>{list.left}</p>}
          </div>
        )}
        <div className="note__bar give">
          <label>
            Project
            <select value={project} onChange={(event) => setPicked(event.target.value)}>
              {projects.map(({ folder, label }) => (
                <option key={folder} value={folder}>
                  {label || "No folder"}
                </option>
              ))}
            </select>
          </label>
          <span className="note__acts">
            {list !== null && (
              <Button kind="plain" title="One task for each item of the list" onPress={() => add("tasks/each")}>
                <Icon name="list" />
                {list.act}
              </Button>
            )}
            <Button kind="primary" title="Enter does it too, Shift+Enter starts a line" onPress={() => add("tasks")}>
              <Icon name="plus" />
              {list === null ? "Add task" : "Add as one task"}
            </Button>
          </span>
        </div>
      </div>
    </Dialog>
  );
}
