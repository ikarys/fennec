import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";

/** Closes one of the two sides. Not X: that key drops a plan, or cancels questions. */
export function CloseSide({ onClose }: { onClose: () => void }) {
  return (
    <Button kind="icon" hot="u" title="Close side" onPress={onClose}>
      <Icon name="close" />
    </Button>
  );
}
