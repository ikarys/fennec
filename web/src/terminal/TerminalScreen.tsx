import { useEffect, useRef } from "react";
import { showTerminal } from "./screen";
import type { Screen } from "./screen";
import "./TerminalScreen.css";

/** Props for {@link TerminalScreen}. */
export interface TerminalScreenProps {
  /** Where it is. */
  address: string;
  /** Another number: it takes the keys again. */
  asked?: number;
  /** What runs in it is over. */
  onEnd: () => void;
}

/** What a terminal shows, and what is typed in it. Taking it away ends nothing. */
export function TerminalScreen({ address, asked = 0, onEnd }: TerminalScreenProps) {
  const box = useRef<HTMLDivElement>(null);
  const screen = useRef<Screen>(null);
  const end = useRef(onEnd);
  end.current = onEnd;
  useEffect(() => {
    if (box.current === null) return;
    screen.current = showTerminal(box.current, address, () => end.current());
    return () => screen.current?.leave();
  }, [address]);
  useEffect(() => screen.current?.focus(), [address, asked]);
  // The keys typed here are for what runs there, not for the page.
  return <div ref={box} className="terminal__screen" onKeyDown={(event) => event.stopPropagation()} />;
}
