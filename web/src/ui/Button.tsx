import { useState } from "react";
import type { ReactNode } from "react";
import "./Button.css";

/** Props for {@link Button}. */
export interface ButtonProps {
  /** `primary` for the one expected action, `danger` for what stops or removes, `icon` for a drawing alone. */
  kind: "primary" | "plain" | "danger" | "quiet" | "icon";
  /** What it does. It stays disabled until done. */
  onPress: () => void | Promise<unknown>;
  children: ReactNode;
  /** It only holds a drawing, whatever its kind: `title` is its name, and its key shows there. */
  bare?: boolean;
  /** The key that presses it, shown on it. */
  hot?: string;
  /** The key only selects it and Enter confirms: one stray key never changes files or stops a work. */
  arm?: boolean;
  disabled?: boolean;
  /** Its name, when it only holds a drawing; its explanation otherwise. */
  title?: string;
}

/** A button that shows its key and cannot be pressed twice. */
export function Button({ kind, onPress, children, hot, arm = false, disabled = false, title, bare = kind === "icon" }: ButtonProps) {
  const [running, setRunning] = useState(false);
  const press = async (): Promise<void> => {
    setRunning(true);
    try {
      await onPress();
    } finally {
      setRunning(false);
    }
  };
  return (
    <button
      type="button"
      className={`button button--${kind}${bare ? " button--bare" : ""}`}
      data-hot={hot}
      aria-keyshortcuts={hot === "↵" ? "Enter" : hot && `${hot} Alt+${hot}`}
      data-arm={arm || undefined}
      disabled={disabled || running}
      title={bare && hot !== undefined ? `${title} (${hot.toUpperCase()}, or Alt+${hot.toUpperCase()} while writing)` : title}
      aria-label={bare ? title : undefined}
      onClick={() => void press()}
    >
      <span className="button__label">{children}</span>
      {hot !== undefined && !bare && <kbd aria-hidden="true">{hot}</kbd>}
    </button>
  );
}
