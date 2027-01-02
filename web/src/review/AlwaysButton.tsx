import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";

/** What still waits for the user once files go by themselves. */
export const STILL_WAIT = "Without a commit. What other agents obey (AGENTS.md, .claude/) and a file you changed meanwhile still wait for you.";

/** Props for {@link AlwaysButton}. */
export interface AlwaysButtonProps {
  onPress: () => Promise<unknown>;
  /** There is little room: only its drawing shows. */
  bare?: boolean;
}

/** Puts the files that wait in the folder, and the next ones of the session without asking. */
export function AlwaysButton({ onPress, bare = false }: AlwaysButtonProps) {
  const name = "Always, in this session";
  return (
    <Button kind={bare ? "icon" : "quiet"} title={bare ? name : STILL_WAIT} onPress={onPress}>
      <Icon name="fileCheck" />
      {!bare && name}
    </Button>
  );
}
