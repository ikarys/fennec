import { terminalAddress } from "../api/client";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { TerminalScreen } from "./TerminalScreen";
import "./TerminalPane.css";

/** Props for {@link TerminalPane}. */
export interface TerminalPaneProps {
  session: string;
  /** Another number: it was asked for again, and takes the keys. */
  asked: number;
  onClose: () => void;
}

/** The terminal of the user, beside the session. Hiding it ends nothing. */
export function TerminalPane({ session, asked, onClose }: TerminalPaneProps) {
  return (
    <aside className="terminal" aria-label="Terminal" onKeyDown={(event) => event.stopPropagation()}>
      <header>
        <Icon name="terminal" />
        <h3>Terminal</h3>
        <p>your machine, your rights: the agent does not see it</p>
        <Button kind="icon" title="Hide the terminal, what runs goes on" onPress={onClose}>
          <Icon name="close" />
        </Button>
      </header>
      <TerminalScreen address={terminalAddress(session)} asked={asked} onEnd={onClose} />
    </aside>
  );
}
