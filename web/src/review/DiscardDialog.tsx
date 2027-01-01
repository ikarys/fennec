import { useState } from "react";
import { ConfirmDialog } from "../ui/ConfirmDialog";

/** Props for {@link DiscardDialog}. */
export interface DiscardDialogProps {
  /** They are the work of a task: it is to do again, unless the user says that it is done. */
  task: boolean;
  onDiscard: (done: boolean) => Promise<unknown>;
  onClose: () => void;
}

/** Asks before the agent's changes are lost. */
export function DiscardDialog({ task, onDiscard, onClose }: DiscardDialogProps) {
  const [done, setDone] = useState(false);
  return (
    <ConfirmDialog title="Discard its changes?" yes="Discard" no="Keep them" onConfirm={() => onDiscard(done)} onClose={onClose}>
      Its changes will be lost. Your own files are not touched.
      {task && (
        <label className="dialog__choice">
          <input type="checkbox" checked={done} onChange={(event) => setDone(event.target.checked)} />
          The task is done: do not put it back in the list
        </label>
      )}
    </ConfirmDialog>
  );
}
