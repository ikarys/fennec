import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Icon } from "../ui/Icon";

/** Props for {@link DiscardDialog}. */
export interface DiscardDialogProps {
  onDiscard: () => Promise<unknown>;
  onClose: () => void;
}

/** Asks before the agent's changes are lost. */
export function DiscardDialog({ onDiscard, onClose }: DiscardDialogProps) {
  return (
    <Dialog title="Discard its changes?" onClose={onClose}>
      <p>Its changes will be lost. Your own files are not touched.</p>
      <div className="dialog__actions">
        <Button kind="danger" onPress={() => onDiscard().then(onClose)}>
          <Icon name="drop" />
          Discard
        </Button>
        <Button kind="quiet" onPress={onClose}>
          Keep them
        </Button>
      </div>
    </Dialog>
  );
}
