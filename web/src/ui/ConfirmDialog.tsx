import type { ReactNode } from "react";
import { Button } from "./Button";
import { Dialog } from "./Dialog";
import { Icon } from "./Icon";

/** Props for {@link ConfirmDialog}. */
export interface ConfirmDialogProps {
  title: string;
  /** What is lost, and what is not. */
  children: ReactNode;
  /** The word on the button that does it. */
  yes: string;
  /** The word on the button that does not. */
  no: string;
  onConfirm: () => Promise<unknown>;
  onClose: () => void;
}

/** Asks before something is lost. */
export function ConfirmDialog({ title, children, yes, no, onConfirm, onClose }: ConfirmDialogProps) {
  return (
    <Dialog title={title} onClose={onClose}>
      <p>{children}</p>
      <div className="dialog__actions">
        <Button kind="danger" onPress={() => onConfirm().then(onClose)}>
          <Icon name="drop" />
          {yes}
        </Button>
        <Button kind="quiet" onPress={onClose}>
          {no}
        </Button>
      </div>
    </Dialog>
  );
}
