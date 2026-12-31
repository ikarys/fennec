import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";

/** What still waits for the user once files go by themselves. */
export const STILL_WAIT = "Without a commit. What other agents obey (AGENTS.md, .claude/) and a file you changed meanwhile still wait for you.";

/** Puts the files that wait in the folder, and the next ones of the session without asking. */
export function AlwaysButton({ onPress }: { onPress: () => Promise<unknown> }) {
  return (
    <Button kind="plain" title={STILL_WAIT} onPress={onPress}>
      <Icon name="folderDown" />
      Always, in this session
    </Button>
  );
}
