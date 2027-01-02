import { useState } from "react";
import { Button } from "../ui/Button";
import "./RemarkField.css";

/** Props for {@link RemarkField}. */
export interface RemarkFieldProps {
  /** What was written before, "" for nothing. */
  initial: string;
  onKeep: (text: string) => void;
  onClose: () => void;
}

/** Where the user writes what they think of a line. */
export function RemarkField({ initial, onKeep, onClose }: RemarkFieldProps) {
  const [text, setText] = useState(initial);
  const keep = (): void => {
    if (text.trim() !== "") onKeep(text.trim());
  };
  return (
    <div className="remark remark--open">
      <textarea
        aria-label="Comment"
        placeholder="What should change here?"
        rows={2}
        autoFocus
        value={text}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Escape") onClose();
          if (event.key !== "Enter" || event.shiftKey) return;
          event.preventDefault();
          keep();
        }}
      />
      <div className="remark__acts">
        <Button kind="plain" disabled={text.trim() === ""} onPress={keep}>
          Add
        </Button>
        <Button kind="quiet" onPress={onClose}>
          Cancel
        </Button>
      </div>
    </div>
  );
}
