import { useState } from "react";
import type { Care } from "../api/types";
import { Acts } from "../ui/Acts";
import { ConfirmDialog } from "../ui/ConfirmDialog";

/** What the user does to keep a session in order. */
export interface Keep {
  /** Puts it away, or takes it back. */
  archive: (id: string, on: boolean) => Promise<unknown>;
  /** Deletes it for good. */
  remove: (id: string) => Promise<unknown>;
  /** Names it. A refusal is thrown: its field shows it. */
  rename: (id: string, title: string) => Promise<unknown>;
}

/** Props for {@link SessionActs}. */
export interface SessionActsProps {
  id: string;
  title: string;
  care: Care;
  keep: Keep;
  /** Its name is about to be typed. */
  onRename: () => void;
}

/** Name a session, put it away, delete it. */
export function SessionActs({ id, title, care, keep, onRename }: SessionActsProps) {
  const [removing, setRemoving] = useState(false);
  const { archived, held, loss } = care;
  return (
    <>
      <Acts
        acts={[
          { icon: "edit", label: "Rename", onPress: onRename },
          archived
            ? { icon: "unarchive", label: "Take out of the archive", onPress: () => void keep.archive(id, false) }
            : { icon: "archive", label: "Archive", held, onPress: () => void keep.archive(id, true) },
          { icon: "drop", label: "Delete", removes: true, held, onPress: () => setRemoving(true) },
        ]}
      />
      {removing && (
        <ConfirmDialog
          title={`Delete “${title || "Untitled"}”?`}
          yes="Delete"
          no="Cancel"
          onConfirm={() => keep.remove(id)}
          onClose={() => setRemoving(false)}
        >
          {loss}
        </ConfirmDialog>
      )}
    </>
  );
}
