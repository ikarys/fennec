import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import "./Behind.css";

/** Props for {@link Behind}. */
export interface BehindProps {
  /** What the user changed meanwhile. */
  said: string;
  disabled: boolean;
  /** Brings it in. */
  onRefresh: () => Promise<unknown>;
}

/** Says that the folder moved on, and offers to follow it. */
export function Behind({ said, disabled, onRefresh }: BehindProps) {
  return (
    <div className="behind" role="status">
      <span>{said}</span>
      <Button kind="plain" disabled={disabled} onPress={onRefresh}>
        <Icon name="reload" />
        Bring up to date
      </Button>
    </div>
  );
}
