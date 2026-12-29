import { useEffect, useState } from "react";
import type { ModelStatus, Queue } from "../api/types";
import { Icon } from "../ui/Icon";
import { ModelLine } from "./ModelLine";
import type { ModelLineProps } from "./ModelLine";
import "./KeysBar.css";

/** Props for {@link KeysBar}. */
export interface KeysBarProps {
  queue: Queue | null;
  model: ModelStatus | null;
  usage: ModelLineProps["usage"];
  online: boolean;
  onOpen: (id: string) => void;
  /** Shows what Fennec costs. */
  onProfile: () => void;
}

/** The bottom line: the keys that work now, what runs, what waits, the model. */
export function KeysBar({ queue, model, usage, online, onOpen, onProfile }: KeysBarProps) {
  const { text, armed } = useHint();
  const running = queue?.running ?? null;
  return (
    <footer className="keys">
      <span className={armed ? "keys__hint keys__hint--armed" : "keys__hint"}>{text}</span>
      {running !== null && (
        <button type="button" className="keys__running" title="Open what runs" onClick={() => onOpen(running.id)}>
          <Icon name="work" spins />
          {running.title || "Untitled"} — {running.standing.label}
        </button>
      )}
      <span>{queue?.summary}</span>
      <button type="button" className="keys__model" onClick={onProfile} title="CPU, memory, GPU and time spent">
        <ModelLine model={model} usage={usage} />
      </button>
      {!online && <span className="keys__lost">Fennec is not running</span>}
    </footer>
  );
}

/** The keys that work now: they depend on where the focus is. */
function useHint(): { text: string; armed: boolean } {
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
  if (focus?.hasAttribute("data-arm")) {
    const name = focus.querySelector(".button__label")?.textContent ?? "";
    return { text: `Enter confirms “${name}” · any other key cancels`, armed: true };
  }
  if (focus?.id === "composer") {
    return { text: "Enter sends · Shift+Enter new line · Esc back to the keys · ↑ ↓ move", armed: false };
  }
  if (focus?.matches('input[type="radio"]')) return { text: "Enter submits · ↑ ↓ choose", armed: false };
  if (focus?.matches("input, textarea, select")) return { text: "Esc back to the keys", armed: false };
  return { text: "J K move · / write · N new · P page · L log · T tasks", armed: false };
}
