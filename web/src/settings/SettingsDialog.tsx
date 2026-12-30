import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import "./SettingsDialog.css";

/** Props for {@link SettingsDialog}. */
export interface SettingsDialogProps {
  /** Pictures are shown in the conversation. */
  pictures: boolean;
  onPictures: () => void;
  onClose: () => void;
}

/** How Fennec looks on this browser. */
export function SettingsDialog({ pictures, onPictures, onClose }: SettingsDialogProps) {
  return (
    <Dialog title="Settings" onClose={onClose}>
      <label className="setting">
        <input type="checkbox" checked={pictures} onChange={onPictures} />
        <span>
          Show pictures in the conversation
          <small>Otherwise each one is a link that opens it in Preview.</small>
        </span>
      </label>
      <div className="dialog__actions">
        <Button kind="plain" onPress={onClose}>
          Close
        </Button>
      </div>
    </Dialog>
  );
}
