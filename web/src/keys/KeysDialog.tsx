import { Fragment } from "react";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import "./KeysDialog.css";

const KEYS = [
  ["ctrl+K", "From anywhere, goes to a session or a screen by typing a few letters"],
  ["j k", "Next and previous session (arrows too)"],
  ["i", "Write in the line; Esc comes back to the keys"],
  ["/", "Commands: yours, the ones of the project, and a few of Fennec"],
  ["#", "In a session, first in the line, sends it elsewhere: a new session, one under this one, the tasks, what is remembered"],
  ["@", "Anywhere in the line, finds a file and writes its path"],
  ["!", "First in the line, runs the rest on your machine: the model reads what it prints"],
  ["n", "New request, in the folder of the open session"],
  ["q", "Quick note, for the tasks"],
  ["ctrl+click", "On a session of the list, opens it beside. Dragging it here does too"],
  ["o", "With two sessions, goes to the other side"],
  ["u", "With two sessions, closes the side you are in"],
  ["b", "Hide or show the sessions"],
  ["l r p f t w", "Chat, Result, Preview, Files, Tasks and Workflow of the open session"],
  ["v", "Split view: the preview or the files beside the chat"],
  ["g a c s h", "Go, Put in my folder, Commit, Stop, Hand over: the key selects the button, Enter confirms"],
  ["1 2 3", "Pick a ready answer, Enter submits"],
  ["y", "Pick the advised answer of every question left"],
  ["d", "Discard, after asking"],
  ["alt ↑ ↓", "On a project: move it. A session changes group from the list under its title"],
  ["?", "This list"],
] as const;

/** Every key, for who forgot one. They act when nothing is being written. */
export function KeysDialog({ onClose }: { onClose: () => void }) {
  return (
    <Dialog title="Keys, when you are not writing" onClose={onClose}>
      <dl className="keys">
        {KEYS.map(([keys, what]) => (
          <Fragment key={keys}>
            <dt>
              {keys.split(" ").map((key) => (
                <kbd key={key}>{key}</kbd>
              ))}
            </dt>
            <dd>{what}</dd>
          </Fragment>
        ))}
      </dl>
      <div className="dialog__actions">
        <Button kind="plain" onPress={onClose}>
          Close
        </Button>
      </div>
    </Dialog>
  );
}
