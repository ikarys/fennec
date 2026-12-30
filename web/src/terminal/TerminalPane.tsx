import { useEffect, useRef } from "react";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { showTerminal } from "./screen";
import type { Screen } from "./screen";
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
  const box = useRef<HTMLDivElement>(null);
  const screen = useRef<Screen>(null);
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    if (box.current === null) return;
    screen.current = showTerminal(box.current, session, () => close.current());
    return () => screen.current?.leave();
  }, [session]);
  useEffect(() => screen.current?.focus(), [session, asked]);
  return (
    // The keys typed here are for the shell, not for the page.
    <aside className="terminal" aria-label="Terminal" onKeyDown={(event) => event.stopPropagation()}>
      <header>
        <Icon name="terminal" />
        <h3>Terminal</h3>
        <p>your machine, your rights: the agent does not see it</p>
        <Button kind="icon" title="Hide the terminal, what runs goes on" onPress={onClose}>
          <Icon name="close" />
        </Button>
      </header>
      <div ref={box} className="terminal__screen" />
    </aside>
  );
}
