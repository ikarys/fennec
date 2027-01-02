import type { KeyboardEvent, Ref } from "react";
import "./Composer.css";

/** Props for {@link Line}. */
export interface LineProps {
  id: string;
  label: string;
  placeholder: string;
  text: string;
  onText: (text: string, caret: number) => void;
  /** The caret moved. */
  onCaret?: (caret: number) => void;
  /** Enter was pressed, without Shift. */
  onSend: () => void;
  /** Any key, before Enter sends: one it prevents goes no further. */
  onKey?: (event: KeyboardEvent) => void;
  /** The list these words open, and its chosen line. */
  list?: { id: string; chosen: string };
  ref?: Ref<HTMLTextAreaElement>;
}

/** Where one writes: it grows with its words, Enter sends, Shift+Enter starts a line. */
export function Line({ id, label, placeholder, text, onText, onCaret, onSend, onKey, list, ref }: LineProps) {
  return (
    <textarea
      id={id}
      ref={ref}
      className="composer__input"
      rows={1}
      aria-label={label}
      aria-autocomplete={list && "list"}
      aria-controls={list?.id}
      aria-activedescendant={list?.chosen}
      placeholder={placeholder}
      value={text}
      onChange={(event) => onText(event.target.value, event.target.selectionEnd)}
      onSelect={(event) => onCaret?.(event.currentTarget.selectionEnd)}
      onKeyDown={(event) => {
        // A word being composed takes its own keys.
        if (event.nativeEvent.isComposing) return;
        onKey?.(event);
        if (event.isDefaultPrevented() || event.key !== "Enter" || event.shiftKey) return;
        event.preventDefault();
        onSend();
      }}
    />
  );
}
