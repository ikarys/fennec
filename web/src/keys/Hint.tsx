import { useEffect, useState } from "react";
import "./Hint.css";

/** Props for {@link Hint}. */
export interface HintProps {
  /** A session is open: there are others to send words to. */
  session: boolean;
  /** There are two sides to go between. */
  two: boolean;
  /** Shows all the keys. */
  onKeys: () => void;
}

/** The keys that work now: they depend on where the focus is. */
export function Hint({ session, two, onKeys }: HintProps) {
  const [focus, setFocus] = useState<Element | null>(null);
  useEffect(() => {
    const look = (): void => setFocus(document.activeElement);
    document.addEventListener("focusin", look);
    document.addEventListener("focusout", look);
    return () => {
      document.removeEventListener("focusin", look);
      document.removeEventListener("focusout", look);
    };
  }, []);
  const armed = focus?.hasAttribute("data-arm") === true;
  return (
    <div className={armed ? "hint hint--armed" : "hint"}>
      <p>{keysAt(focus, session, two)}</p>
      <button type="button" onClick={onKeys}>
        <kbd>?</kbd> All the keys
      </button>
    </div>
  );
}

/** What the keys do from there. */
function keysAt(focus: Element | null, session: boolean, two: boolean): string {
  if (focus?.hasAttribute("data-arm")) {
    return `Enter confirms “${focus.querySelector(".button__label")?.textContent ?? ""}” · any other key cancels`;
  }
  if (focus?.matches(".composer__input")) return `Enter sends · Shift+Enter new line · / commands · ${session ? "# send to · " : ""}@ file · ! run · Esc back to the keys`;
  if (focus?.matches('input[type="radio"]')) return "Enter submits · ↑ ↓ choose";
  if (focus?.matches("input, textarea, select")) return "Esc back to the keys";
  if (focus?.matches(".tree__project > .tree__head > .tree__fold")) return "Enter folds · Alt+↑ Alt+↓ move the project";
  return `J K move · ${two ? "O other side · U close side · " : ""}I write · / commands · N new · Q quick note · B sessions`;
}
