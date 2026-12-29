import { ConfirmDialog } from "../ui/ConfirmDialog";

/** Props for {@link DiscardDialog}. */
export interface DiscardDialogProps {
  onDiscard: () => Promise<unknown>;
  onClose: () => void;
}

/** Asks before the agent's changes are lost. */
export function DiscardDialog({ onDiscard, onClose }: DiscardDialogProps) {
  return (
    <ConfirmDialog title="Discard its changes?" yes="Discard" no="Keep them" onConfirm={onDiscard} onClose={onClose}>
      Its changes will be lost. Your own files are not touched.
    </ConfirmDialog>
  );
}
