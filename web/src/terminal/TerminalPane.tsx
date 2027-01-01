import type { ReactNode } from "react";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { TerminalScreen } from "./TerminalScreen";
import "./TerminalPane.css";

/** Props for {@link TerminalPane}. */
export interface TerminalPaneProps {
  /** Where it is. */
  address: string;
  /** Another number: it was asked for again, and takes the keys. */
  asked: number;
  /** Its name. */
  title?: string;
  /** What is said of it, beside its name. */
  about?: ReactNode;
  /** Its buttons, before the one that hides it. */
  tools?: ReactNode;
  /** What runs in it is over. */
  onEnd: () => void;
  onClose: () => void;
}

/** A terminal beside the session: the one of the user, when nothing else is said. Hiding it ends nothing. */
export function TerminalPane({ address, asked, title = "Terminal", about = "your machine, your rights: the agent does not see it", tools, onEnd, onClose }: TerminalPaneProps) {
  return (
    <aside className="terminal-pane" aria-label={title} onKeyDown={(event) => event.stopPropagation()}>
      <header>
        <Icon name="terminal" />
        <h3>{title}</h3>
        <p>{about}</p>
        {tools}
        <Button kind="icon" title={`Hide ${title.toLowerCase()}`} onPress={onClose}>
          <Icon name="close" />
        </Button>
      </header>
      <TerminalScreen address={address} asked={asked} onEnd={onEnd} />
    </aside>
  );
}
