import { useContext, useEffect, useState } from "react";
import type { RefObject } from "react";
import { quote } from "../composer/quote";
import { SessionContext } from "../steps/session";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { zoom } from "../ui/zoom";
import "./QuoteButton.css";

/** A selected passage, and where it ends inside the log. */
interface Picked {
  text: string;
  top: number;
  left: number;
}

/** Room kept for the button at the right edge, in pixels. */
const WIDE = 90;

/** The passage selected inside `within`, `null` when there is none or it reaches outside. */
function picked(within: HTMLElement): Picked | null {
  const selection = document.getSelection();
  if (selection === null || selection.isCollapsed || selection.rangeCount === 0) return null;
  const text = selection.toString().trim();
  const range = selection.getRangeAt(0);
  if (text === "" || !within.contains(range.commonAncestorContainer)) return null;
  // Under the end of its last line, where the pointer stopped.
  const end = [...range.getClientRects()].at(-1) ?? range.getBoundingClientRect();
  const box = within.getBoundingClientRect();
  const scale = zoom();
  return { text, top: (end.bottom - box.top) / scale + 4, left: Math.max(0, Math.min((end.right - box.left) / scale, box.width / scale - WIDE)) };
}

/** Props for {@link QuoteButton}. */
export interface QuoteButtonProps {
  /** Where a passage can be selected. The button is placed inside it. */
  within: RefObject<HTMLElement | null>;
}

/** Shown under a selected passage: it puts the passage in the line, as a quote to answer. */
export function QuoteButton({ within }: QuoteButtonProps) {
  const [at, setAt] = useState<Picked | null>(null);
  const session = useContext(SessionContext);
  useEffect(() => {
    const look = (): void => setAt(within.current === null ? null : picked(within.current));
    document.addEventListener("selectionchange", look);
    return () => document.removeEventListener("selectionchange", look);
  }, [within]);
  if (at === null) return null;
  const reply = (): void => {
    quote(at.text, session);
    document.getSelection()?.removeAllRanges();
    setAt(null);
  };
  return (
    // The selection must outlive the press.
    <div className="quote" style={{ top: at.top, left: at.left }} onMouseDown={(event) => event.preventDefault()}>
      <Button kind="plain" title="Quote" onPress={reply}>
        <Icon name="back" />
        Reply
      </Button>
    </div>
  );
}
