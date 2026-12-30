import { useImperativeHandle, useLayoutEffect, useRef } from "react";
import type { KeyboardEvent, Ref } from "react";
import "./Composer.css";

/** The most a line grows, in pixels. */
const TALLEST = 220;

/** Props for {@link Line}. */
export interface LineProps {
  id: string;
  label: string;
  placeholder: string;
  text: string;
  onText: (text: string) => void;
  /** Enter was pressed, without Shift. */
  onSend: () => void;
  /** Any key, before Enter sends: one it prevents goes no further. */
  onKey?: (event: KeyboardEvent) => void;
  /** The list these words open, and its chosen line. */
  list?: { id: string; chosen: string };
  ref?: Ref<HTMLTextAreaElement>;
}

/** Where one writes: it grows with its words, Enter sends, Shift+Enter starts a line. */
export function Line({ id, label, placeholder, text, onText, onSend, onKey, list, ref }: LineProps) {
  const field = useRef<HTMLTextAreaElement>(null);
  useImperativeHandle(ref, () => field.current as HTMLTextAreaElement, []);
  useLayoutEffect(() => {
    const line = field.current;
    if (line === null) return;
    line.style.height = "auto";
    line.style.height = `${Math.min(TALLEST, line.scrollHeight)}px`;
  }, [text, placeholder]);
  return (
    <textarea
      id={id}
      ref={field}
      className="composer__input"
      rows={1}
      aria-label={label}
      aria-autocomplete={list && "list"}
      aria-controls={list?.id}
      aria-activedescendant={list?.chosen}
      placeholder={placeholder}
      value={text}
      onChange={(event) => onText(event.target.value)}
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
