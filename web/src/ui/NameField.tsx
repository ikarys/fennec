import { useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { reason } from "./text";
import "./NameField.css";

/** Props for {@link NameField}. */
export interface NameFieldProps {
  /** What is being named. */
  label: string;
  /** The name it has now. */
  initial?: string;
  /** The name makes something: only Enter gives it, even the one proposed, and leaving the field gives up. */
  makes?: boolean;
  /** Gives the name. A refusal is thrown: the field shows it and stays. */
  onName: (name: string) => Promise<unknown>;
  /** Named, or given up. */
  onClose: () => void;
}

/** A name, typed in place. Enter or leaving the field keeps it, Escape does not. See `makes` for one that is not kept so easily. */
export function NameField({ label, initial = "", makes = false, onName, onClose }: NameFieldProps) {
  const [name, setName] = useState(initial);
  const [refusal, setRefusal] = useState("");
  // Leaving the field comes right after Enter: the name is only given once.
  const giving = useRef(false);
  const keep = async (): Promise<void> => {
    if (giving.current) return;
    const wanted = name.trim();
    if (wanted === "" || (wanted === initial && !makes)) return onClose();
    giving.current = true;
    try {
      await onName(wanted);
      onClose();
    } catch (problem) {
      setRefusal(reason(problem));
      giving.current = false;
    }
  };
  const press = (event: KeyboardEvent): void => {
    if (event.key !== "Enter" && event.key !== "Escape") return;
    event.preventDefault();
    // The keys of the page would leave the field, which keeps the name.
    event.stopPropagation();
    if (event.key === "Enter") void keep();
    else {
      giving.current = true;
      onClose();
    }
  };
  return (
    <span className="naming">
      <input
        type="text"
        autoFocus
        autoComplete="off"
        aria-label={label}
        placeholder={label}
        aria-invalid={refusal !== ""}
        value={name}
        onFocus={(event) => event.target.select()}
        onChange={(event) => setName(event.target.value)}
        onKeyDown={press}
        onBlur={() => (refusal === "" && !makes ? void keep() : onClose())}
      />
      {refusal !== "" && <span role="alert">{refusal}</span>}
    </span>
  );
}
