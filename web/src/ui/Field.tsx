import { useId, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import "./Field.css";

/** Props for {@link Field}. */
export interface FieldProps {
  label: string;
  /** What is kept now. */
  value: string;
  placeholder?: string;
  /** It may take several lines. */
  long?: boolean;
  /** Values to propose. Any other can be typed. */
  among?: string[];
  /** Ready to be typed over. */
  autoFocus?: boolean;
  /** It cannot be changed here. */
  disabled?: boolean;
  /** Keeps what was typed. Resolves once it is kept, or refused. */
  onSave: (value: string) => Promise<unknown>;
}

/** A text that reads as text, and is changed in place. Leaving it keeps what was typed, Escape does not. */
export function Field({ label, value, placeholder, long = false, among, autoFocus = false, disabled, onSave }: FieldProps) {
  // Only what is being typed: the rest comes from outside.
  const [typed, setTyped] = useState<string | null>(null);
  const dropped = useRef(false);
  const save = async (): Promise<void> => {
    if (typed !== null && typed !== value && !dropped.current) await onSave(typed);
    dropped.current = false;
    setTyped(null);
  };
  const press = (event: KeyboardEvent<HTMLElement>): void => {
    const keeps = event.key === "Enter" && !event.shiftKey;
    if (!keeps && event.key !== "Escape") return;
    event.preventDefault();
    dropped.current = !keeps;
    event.currentTarget.blur();
  };
  const proposed = useId();
  const Tag = long ? "textarea" : "input";
  return (
    <>
      <Tag
        className="field"
        {...(long ? { rows: 1 } : { type: "text", list: among && proposed })}
        autoComplete="off"
        autoFocus={autoFocus}
        disabled={disabled}
        aria-label={label}
        placeholder={placeholder}
        value={typed ?? value}
        onFocus={({ target }: { target: { select: () => void } }) => autoFocus && target.select()}
        onChange={({ target }: { target: { value: string } }) => setTyped(target.value)}
        onKeyDown={press}
        onBlur={() => void save()}
      />
      {among && (
        <datalist id={proposed}>
          {among.map((one) => (
            <option key={one} value={one} />
          ))}
        </datalist>
      )}
    </>
  );
}
