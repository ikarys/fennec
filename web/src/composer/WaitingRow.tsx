import type { Waiting } from "../api/types";
import { HandedFiles } from "../files/HandedFiles";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import "./WaitingRow.css";

/** Props for {@link WaitingRow}. */
export interface WaitingRowProps {
  message: Waiting;
  /** Address of the files of the conversation, ended by `/`. */
  filesUrl: string;
  /** Stops what runs, to send it at once. */
  onHurry: () => Promise<unknown>;
  /** Takes it back in the line. */
  onChange: () => Promise<unknown>;
  onRemove: () => Promise<unknown>;
}

/** A message said while the agent works, until it is read. */
export function WaitingRow({ message: { text, files, when, can_hurry }, filesUrl, onHurry, onChange, onRemove }: WaitingRowProps) {
  return (
    <div className="waiting">
      <Icon name="clock" />
      <HandedFiles files={files} url={filesUrl} />
      <p title={text}>{text}</p>
      <small>{when}</small>
      {can_hurry && (
        <Button kind="icon" title="Stop what it does and send this now" onPress={onHurry}>
          <Icon name="send" />
        </Button>
      )}
      <Button kind="icon" title="Take it back to change it" onPress={onChange}>
        <Icon name="edit" />
      </Button>
      <Button kind="icon" title="Remove" onPress={onRemove}>
        <Icon name="close" />
      </Button>
    </div>
  );
}
