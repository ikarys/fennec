import { useEffect, useState } from "react";
import "./Hint.css";

/** The keys that work now: they depend on where the focus is. `onKeys` shows them all. */
export function Hint({ onKeys }: { onKeys: () => void }) {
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
      <p>{keysAt(focus)}</p>
      <button type="button" onClick={onKeys}>
        <kbd>?</kbd> All the keys
      </button>
    </div>
  );
}

/** What the keys do from there. */
function keysAt(focus: Element | null): string {
  if (focus?.hasAttribute("data-arm")) {
    return `Enter confirms “${focus.querySelector(".button__label")?.textContent ?? ""}” · any other key cancels`;
  }
  if (focus?.matches(".composer__input")) return "Enter sends · Shift+Enter new line · / commands · # send to · @ file · ! run · Esc back to the keys";
  if (focus?.matches('input[type="radio"]')) return "Enter submits · ↑ ↓ choose";
  if (focus?.matches("input, textarea, select")) return "Esc back to the keys";
  if (focus?.matches(".tree__project > .tree__head > .tree__fold")) return "Enter folds · Alt+↑ Alt+↓ move the project";
  return "J K move · I write · / commands · N new · Q quick note · B sessions";
}
